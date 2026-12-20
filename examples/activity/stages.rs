pub const STAGES: [(&str, &str); 3] = [
    ("09:15:03", "准备资源"),
    ("09:15:08", "构建索引"),
    ("09:15:16", "检查结果"),
];

pub fn batch(group: usize, i: usize) -> String {
    let status = if i.is_multiple_of(7) {
        "重试"
    } else {
        "完成"
    };
    format!(
        "batch_{i:02}   {status}    {:3} ms",
        25 + group * 50 + i * 3
    )
}
