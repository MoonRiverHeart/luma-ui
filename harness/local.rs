//! Bounded, read-only workspace tools. No shell or model is involved.
use super::session::limit;
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::{Component, Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

const FILE_LIMIT: u64 = 512 * 1024;
const ENTRY_LIMIT: usize = 4096;

fn check(stop: &AtomicBool) -> Result<(), String> {
    if stop.load(Ordering::Relaxed) {
        Err("已停止".into())
    } else {
        Ok(())
    }
}

fn ignored(name: &std::ffi::OsStr) -> bool {
    let name = name.to_string_lossy();
    name.starts_with('.') || matches!(name.as_ref(), "target" | "node_modules" | "build" | "dist")
}

fn files(root: &Path, stop: &AtomicBool) -> Result<Vec<PathBuf>, String> {
    let mut result = Vec::new();
    let mut dirs = vec![PathBuf::new()];
    let mut visited = 0;
    while let Some(dir) = dirs.pop() {
        let entries = fs::read_dir(root.join(&dir)).map_err(|e| format!("无法扫描目录：{e}"))?;
        for entry in entries {
            check(stop)?;
            visited += 1;
            if visited > ENTRY_LIMIT {
                return Err(format!("目录项超过 {ENTRY_LIMIT} 个，请选择更小的工作区。"));
            }
            let entry = entry.map_err(|e| e.to_string())?;
            let name = entry.file_name();
            if ignored(&name) {
                continue;
            }
            let kind = entry.file_type().map_err(|e| e.to_string())?;
            if kind.is_dir() {
                dirs.push(dir.join(name));
            } else if kind.is_file() {
                result.push(dir.join(name));
            }
        }
    }
    result.sort();
    Ok(result)
}

fn read(root: &Path, file: &Path) -> Result<String, String> {
    let mut path = root.to_owned();
    let mut regular = false;
    for part in file.components() {
        match part {
            Component::CurDir => continue,
            Component::Normal(name) if !ignored(name) => path.push(name),
            _ => return Err("请使用工作区内的非隐藏文件相对路径。".into()),
        }
        let meta = path
            .symlink_metadata()
            .map_err(|e| format!("无法读取：{e}"))?;
        if meta.is_symlink() || !path.starts_with(root) {
            return Err("不读取符号链接。".into());
        }
        regular = meta.is_file();
        if regular && meta.len() > FILE_LIMIT {
            return Err("文件超过 512 KiB。".into());
        }
    }
    if !regular {
        return Err("请输入文件路径，例如「读取 README.md」。".into());
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|f| f.take(FILE_LIMIT + 1).read_to_end(&mut bytes))
        .map_err(|e| format!("无法读取：{e}"))?;
    if bytes.len() as u64 > FILE_LIMIT {
        return Err("文件超过 512 KiB。".into());
    }
    if bytes.contains(&0) {
        return Err("不支持二进制文件。".into());
    }
    String::from_utf8(bytes).map_err(|_| "仅支持 UTF-8 文本。".into())
}

fn overview(root: &Path, files: &[PathBuf]) -> String {
    let mut entries = BTreeMap::new();
    for file in files {
        let mut parts = file.iter();
        let name = parts.next().unwrap().to_string_lossy();
        let count = entries.entry(name).or_insert(0);
        if parts.next().is_some() {
            *count += 1;
        }
    }
    let readme = read(root, Path::new("README.md")).unwrap_or_default();
    let title = readme
        .lines()
        .find_map(|s| s.strip_prefix("# "))
        .unwrap_or("项目结构");
    let mut lines = vec![format!("{}  ·  {} 个文件", limit(title, 80), files.len())];
    for (name, n) in entries.iter().take(40) {
        lines.push(if *n == 0 {
            name.to_string()
        } else {
            format!("{name}/    {n} 个文件")
        });
    }
    if entries.len() > 40 {
        lines.push("仅展示前 40 项。".into());
    }
    lines.join("\n")
}

fn language(path: &Path) -> Option<&'static str> {
    Some(match path.extension()?.to_str()? {
        "rs" => "Rust",
        "c" | "h" => "C",
        "cc" | "cpp" | "hpp" => "C++",
        "py" => "Python",
        "ts" | "tsx" => "TypeScript",
        "js" | "jsx" => "JavaScript",
        "ets" => "ArkTS",
        "go" => "Go",
        "swift" => "Swift",
        "java" => "Java",
        "kt" => "Kotlin",
        "sh" => "Shell",
        _ => return None,
    })
}

pub(super) fn run(
    root: &Path,
    prompt: &str,
    stop: &AtomicBool,
    step: &mut dyn FnMut(&str, &str),
) -> Result<String, String> {
    check(stop)?;
    let prompt = prompt.trim();
    if prompt.is_empty() {
        return Err("请输入任务。".into());
    }
    if let Some(path) = prompt.strip_prefix("读取") {
        let path = path.trim();
        step("读取文件", path);
        let text = read(root, Path::new(path))?;
        check(stop)?;
        let n = text.lines().count();
        step("生成预览", &format!("共 {n} 行，最多显示 8192 个字符"));
        return Ok(format!("{path}  ·  {n} 行\n\n{}", limit(&text, 8192)));
    }
    let query = prompt.strip_prefix("搜索").unwrap_or(prompt).trim();
    if query.is_empty() {
        return Err("请输入搜索关键字。".into());
    }
    step("扫描工作区", "跳过隐藏项、构建目录和符号链接");
    let paths = files(root, stop)?;
    check(stop)?;
    if prompt == "概览项目结构" {
        step("整理项目结构", &format!("发现 {} 个文件", paths.len()));
        return Ok(overview(root, &paths));
    }
    let count = prompt == "统计代码行数";
    if count {
        step("统计代码行数", "按语言汇总，包含空行和注释");
    } else {
        step("搜索文本", &format!("按关键词「{query}」逐行匹配"));
    }
    let mut totals = BTreeMap::new();
    let mut matches = Vec::new();
    let mut bytes = 0;
    let mut hits = 0;
    let mut scanned = 0;
    for path in paths {
        check(stop)?;
        let lang = if count { language(&path) } else { None };
        if count && lang.is_none() {
            continue;
        }
        let Ok(text) = read(root, &path) else {
            continue;
        };
        bytes += text.len();
        if bytes > 32 * 1024 * 1024 {
            return Err("文本总量超过 32 MiB，请选择更小的工作区。".into());
        }
        scanned += 1;
        if let Some(lang) = lang {
            let n = text.lines().count();
            *totals.entry(lang).or_insert(0) += n;
            hits += n;
        } else {
            for (i, line) in text.lines().enumerate() {
                if line.contains(query) {
                    hits += 1;
                    if matches.len() < 40 {
                        matches.push(format!(
                            "{}:{}    {}",
                            path.display(),
                            i + 1,
                            limit(line.trim(), 140)
                        ));
                    }
                }
            }
        }
    }
    step("汇总结果", &format!("已读取 {scanned} 个文本文件"));
    if count {
        let mut lines = vec![format!(
            "{scanned} 个源文件  ·  共 {hits} 行（含空行和注释）"
        )];
        let mut ranked: Vec<_> = totals.into_iter().collect();
        ranked.sort_by_key(|&(_, n)| std::cmp::Reverse(n));
        lines.extend(
            ranked
                .into_iter()
                .map(|(name, n)| format!("{name}    {n} 行")),
        );
        Ok(lines.join("\n"))
    } else {
        matches.insert(0, format!("关键词「{query}」  ·  匹配 {hits} 行"));
        if hits > 40 {
            matches.push("仅展示前 40 条匹配。".into());
        }
        Ok(matches.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_read_only_workspace_text() {
        let root = std::env::temp_dir().join(format!("luma-tools-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        fs::create_dir(root.join("src")).unwrap();
        fs::create_dir(root.join("target")).unwrap();
        fs::write(root.join("src/lib.rs"), "// 源码\nfn run() {}\n").unwrap();
        fs::write(root.join("README.md"), "# 示例").unwrap();
        fs::write(root.join("target/output.rs"), "// 源码").unwrap();
        fs::write(root.join(".secret"), "源码").unwrap();
        fs::write(root.join("data.bin"), "\0源码").unwrap();
        let stop = AtomicBool::new(false);
        let task = |s| run(&root, s, &stop, &mut |_, _| {});
        let tree = task("概览项目结构").unwrap();
        assert!(tree.contains("示例") && tree.contains("src/") && !tree.contains("target"));
        assert!(task("统计代码行数").unwrap().contains("Rust    2 行"));
        assert!(task("读取 ./src/lib.rs").unwrap().contains("fn run()"));
        let search = task("搜索 源码").unwrap();
        assert!(search.contains("匹配 1 行") && search.contains("lib.rs:1"));
        assert_eq!(task("源码").unwrap(), search);
        for bad in [
            "",
            "搜索",
            "读取",
            "读取 ../x",
            "读取 .secret",
            "读取 data.bin",
        ] {
            assert!(task(bad).is_err(), "{bad}");
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("src", root.join("link")).unwrap();
            assert!(task("读取 link/lib.rs").is_err());
            assert_eq!(task("概览项目结构").unwrap(), tree);
        }
        stop.store(true, Ordering::Relaxed);
        assert!(task("概览项目结构").is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
