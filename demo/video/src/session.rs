//! The feed worker stores only the Bilibili session cookie. Profiles and
//! private feeds are always fetched from the API, never trusted from disk.
pub(super) const MAX_LEN: usize = 2048;
pub(super) const EXPIRED: &str = "登录已失效";

pub(super) fn valid(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_LEN
        && value
            .bytes()
            .all(|c| c.is_ascii_graphic() && !matches!(c, b';' | b',' | b'"' | b'\\'))
}

pub(super) trait Store {
    fn read(&self) -> Result<Option<String>, ()>;
    fn write(&self, session: Option<&str>) -> Result<(), ()>;
}

pub(super) struct Device;

#[cfg(any(
    windows,
    target_os = "macos",
    target_os = "ios",
    all(target_os = "linux", not(target_env = "ohos"))
))]
mod native {
    use super::*;
    use keyring::{Entry, Error};

    fn entry() -> Result<Entry, ()> {
        Entry::new("dev.luma.demo.bilibili", "video-session").map_err(|_| ())
    }

    impl Store for Device {
        fn read(&self) -> Result<Option<String>, ()> {
            match entry()?.get_password() {
                Ok(value) => Ok(Some(value)),
                Err(Error::NoEntry) => Ok(None),
                Err(_) => Err(()),
            }
        }
        fn write(&self, session: Option<&str>) -> Result<(), ()> {
            let entry = entry()?;
            match session {
                Some(s) => entry.set_password(s).map_err(|_| ()),
                None => match entry.delete_credential() {
                    Ok(()) | Err(Error::NoEntry) => Ok(()),
                    Err(_) => Err(()),
                },
            }
        }
    }
}

#[cfg(any(target_os = "android", target_env = "ohos"))]
mod native {
    use super::*;
    unsafe extern "C" {
        fn luma_session_read(out: *mut u8, capacity: usize) -> i32;
        fn luma_session_write(data: *const u8, len: usize) -> i32;
    }
    impl Store for Device {
        fn read(&self) -> Result<Option<String>, ()> {
            let mut bytes = vec![0; MAX_LEN];
            // SAFETY: the bridge writes at most capacity bytes during this call.
            let n = unsafe { luma_session_read(bytes.as_mut_ptr(), bytes.len()) };
            match usize::try_from(n).map_err(|_| ())? {
                0 => Ok(None),
                n if n <= MAX_LEN => {
                    bytes.truncate(n);
                    String::from_utf8(bytes).map(Some).map_err(|_| ())
                }
                _ => Err(()),
            }
        }
        fn write(&self, session: Option<&str>) -> Result<(), ()> {
            let bytes = session.unwrap_or_default().as_bytes();
            // SAFETY: bytes remain valid throughout the synchronous call.
            // A zero length removes the entry.
            match unsafe { luma_session_write(bytes.as_ptr(), bytes.len()) } {
                0 => Ok(()),
                _ => Err(()),
            }
        }
    }
}

#[cfg(not(any(
    windows,
    target_os = "macos",
    target_os = "ios",
    target_os = "linux",
    target_os = "android"
)))]
impl Store for Device {
    fn read(&self) -> Result<Option<String>, ()> {
        Err(())
    }
    fn write(&self, _: Option<&str>) -> Result<(), ()> {
        Err(())
    }
}

pub(super) struct Account {
    pub session: String,
    pub mid: u64,
    pub name: String,
}

pub(super) struct Session<S> {
    pub account: Option<Account>,
    pub saved: bool,
    checked: bool,
    store: S,
}

impl<S: Store> Session<S> {
    pub fn new(store: S, preview: bool) -> Self {
        Self {
            account: None,
            saved: false,
            checked: preview,
            store,
        }
    }

    /// A temporary network failure leaves the credential and the retry path intact.
    pub fn restore(
        &mut self,
        verify: impl FnOnce(String) -> Result<Account, &'static str>,
    ) -> Result<(), &'static str> {
        if self.checked {
            return Ok(());
        }
        match self.store.read() {
            Ok(Some(value)) if valid(&value) => {
                self.account = Some(verify(value)?);
                self.saved = true;
            }
            Ok(Some(_)) => return Err(EXPIRED),
            Ok(None) => {}
            // An unavailable keyring must not prevent an in-memory QR login.
            Err(()) => return Ok(()),
        }
        self.checked = true;
        Ok(())
    }

    pub fn accept(&mut self, account: Account) {
        self.saved = self.store.write(Some(&account.session)).is_ok();
        self.account = Some(account);
        self.checked = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    struct Memory(RefCell<Option<String>>);

    impl Store for &Memory {
        fn read(&self) -> Result<Option<String>, ()> {
            Ok(self.0.borrow().clone())
        }
        fn write(&self, value: Option<&str>) -> Result<(), ()> {
            *self.0.borrow_mut() = value.map(str::to_owned);
            Ok(())
        }
    }

    fn account(value: String) -> Account {
        Account {
            session: value,
            mid: 42,
            name: "Luma".into(),
        }
    }

    #[test]
    fn restart_revalidates_once_and_a_network_failure_does_not_forget_the_login() {
        let store = Memory::default();
        let mut session = Session::new(&store, false);
        session.accept(account("fixture%2C123".into()));
        assert!(session.saved);
        drop(session);

        let mut next = Session::new(&store, false);
        assert_eq!(next.restore(|_| Err("连接失败")), Err("连接失败"));
        assert!(next.account.is_none());
        next.restore(|s| {
            assert_eq!(s, "fixture%2C123");
            Ok(Account {
                name: "New name".into(),
                ..account(s)
            })
        })
        .unwrap();
        assert_eq!(next.account.as_ref().unwrap().name, "New name");
        next.restore(|_| panic!("duplicate verification")).unwrap();
        assert!(next.saved);
        (&store).write(None).unwrap();
        let mut guest = Session::new(&store, false);
        guest.restore(|_| panic!("signed out")).unwrap();
        assert!(guest.account.is_none());
    }

    #[test]
    fn expired_or_malformed_values_cannot_authenticate() {
        let store = Memory::default();
        (&store).write(Some("expired")).unwrap();
        let mut session = Session::new(&store, false);
        assert_eq!(session.restore(|_| Err(EXPIRED)), Err(EXPIRED));
        for value in [
            "",
            "a; other=1",
            "a;b",
            "a\rb",
            "a\nb",
            &"x".repeat(MAX_LEN + 1),
        ] {
            (&store).write(Some(value)).unwrap();
            assert_eq!(
                session.restore(|_| panic!("unsafe cookie forwarded")),
                Err(EXPIRED)
            );
            assert!(session.account.is_none());
        }
    }

    struct Unavailable;
    impl Store for Unavailable {
        fn read(&self) -> Result<Option<String>, ()> {
            panic!("preview read the keyring")
        }
        fn write(&self, _: Option<&str>) -> Result<(), ()> {
            Err(())
        }
    }

    #[test]
    fn previews_are_public_and_failed_writes_are_reported_as_temporary() {
        let mut preview = Session::new(Unavailable, true);
        preview
            .restore(|_| panic!("preview verified an account"))
            .unwrap();
        assert!(preview.account.is_none());

        let mut interactive = Session::new(Unavailable, false);
        interactive.accept(account("fixture".into()));
        assert!(!interactive.saved);
        assert_eq!(interactive.account.unwrap().mid, 42);
    }
}
