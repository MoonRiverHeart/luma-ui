use super::*;
#[derive(Default)]
pub(super) struct Calculator {
    pub display: String,
    left: f64,
    op: Option<char>,
    fresh: bool,
}
impl Calculator {
    fn value(&self) -> f64 {
        self.display.parse().unwrap_or_default()
    }
    fn result(&mut self, n: f64) {
        self.display = if !n.is_finite() {
            "错误".into()
        } else if n.abs() >= 1e12 {
            format!("{n:.7e}")
        } else {
            format!("{:.9}", n)
                .trim_end_matches('0')
                .trim_end_matches('.')
                .to_string()
        };
        self.fresh = true
    }
    fn press(&mut self, key: char) {
        let v = self.value();
        match key {
            'C' => *self = Self::default(),
            '⌫' => {
                if self.fresh {
                    self.display.clear()
                } else {
                    self.display.pop();
                }
                self.fresh = false
            }
            '±' => {
                self.result(-v);
                self.fresh = false;
            }
            '%' => self.result(v / 100.),
            '+' | '−' | '×' | '÷' | '=' => {
                if let Some(op) = self.op.take()
                    && !self.fresh
                {
                    self.result(match op {
                        '+' => self.left + v,
                        '−' => self.left - v,
                        '×' => self.left * v,
                        _ => self.left / v,
                    })
                }
                if key != '=' {
                    self.left = self.value();
                    self.op = Some(key)
                }
                self.fresh = true;
            }
            _ => {
                if self.fresh {
                    self.display.clear();
                    self.fresh = false
                }
                if key == '.' && self.display.contains('.') {
                    return;
                }
                if key == '.' && self.display.is_empty() {
                    self.display.push('0')
                }
                if self.display == "0" && key != '.' {
                    self.display.clear()
                }
                if self.display.len() < 13 {
                    self.display.push(key)
                }
            }
        }
    }
    pub fn show(&mut self, ui: &mut Ui, b: Rect) {
        let t = ui.theme;
        let h = (b.h * 0.22).clamp(30., 116.);
        let pitch = ((b.h - h) / 5.).min(b.w / 4.).min(88.);
        let gap = (pitch * 0.09).clamp(2., 8.);
        let width = (pitch * 1.22).min(b.w / 4.);
        let top = b.bottom() - 5. * pitch;
        let x = b.cx() - 2. * width;
        let q = r(x, b.y, 4. * width - gap, top - b.y);
        let size = (q.w / (self.display.len().max(1) as f32 * 0.66))
            .min(q.h * 0.65)
            .min(60.);
        let display = if self.display.is_empty() {
            "0"
        } else {
            &self.display
        };
        ui.paint.text(q, display, Text::new(size, t.text).right());
        if let Some(op) = self.op {
            title(
                &mut ui.paint,
                r(q.x, q.y, q.w, 18.),
                &format!("{}  {}", self.left, op),
                13.,
                t.accent,
            )
        }
        for (i, k) in "C±%÷789×456−123+⌫0.=".chars().enumerate() {
            let key = r(
                x + (i % 4) as f32 * width,
                top + (i / 4) as f32 * pitch,
                width,
                pitch,
            )
            .inset(gap / 2.);
            let operator = i % 4 == 3;
            let fill = if k == '=' {
                t.accent
            } else if operator {
                mix(t.surface, t.accent, 0.19)
            } else if i < 3 {
                mix(t.soft, t.text, 0.06)
            } else {
                t.surface
            };
            let ink = if k == '=' {
                WHITE
            } else if operator {
                mix(t.text, t.accent, 0.68)
            } else {
                t.text
            };
            if ui.pressable_at(key, |p, a, hot, down| {
                p.rounded(a, a.h * 0.5, mix(fill, t.accent, hot * 0.11 + down * 0.25));
                let d = (a.h * 0.18).min(8.);
                let (x, y) = (a.cx(), a.cy());
                match k {
                    '⌫' => {
                        p.line(
                            &[
                                (x - d * 1.3, y),
                                (x - d * 0.6, y - d * 0.8),
                                (x + d * 1.2, y - d * 0.8),
                                (x + d * 1.2, y + d * 0.8),
                                (x - d * 0.6, y + d * 0.8),
                                (x - d * 1.3, y),
                            ],
                            1.6,
                            ink,
                        );
                        for j in [-0.35, 0.35] {
                            p.line(
                                &[(x - 0.1 * d, y - j * d), (x + 0.6 * d, y + j * d)],
                                1.5,
                                ink,
                            )
                        }
                    }
                    '÷' | '−' | '±' => {
                        p.line(&[(x - d, y), (x + d, y)], 1.9, ink);
                        if k == '÷' {
                            for j in [-0.77, 0.77] {
                                p.circle(x, y + d * j, 1.6, ink)
                            }
                        }
                        if k == '±' {
                            p.line(&[(x, y - d), (x, y + d * 0.55)], 1.6, ink);
                            p.line(&[(x - d, y + d), (x + d, y + d)], 1.6, ink)
                        }
                    }
                    _ => center(p, a, &k.to_string(), (a.h * 0.53).min(26.), ink),
                }
            }) {
                self.press(k);
                ui.request_redraw()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arithmetic() {
        for (keys, out) in [
            ("1.5×4=", "6"),
            ("3÷0=", "错误"),
            ("14−5+3=", "12"),
            ("25%", "0.25"),
        ] {
            let mut c = Calculator::default();
            for k in keys.chars() {
                c.press(k)
            }
            assert_eq!(c.display, out);
        }
    }
}
