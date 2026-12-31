use super::*;

#[test]
fn only_old_work_dirs_are_abandoned() {
    let cache = env::temp_dir().join(format!("bk-abandoned-{}", std::process::id()));
    // Past the highest process id Linux gives.
    let [old, new, other] = [
        "bk-sandbox-99999999-0",
        "bk-sandbox-99999999-1",
        "other-99999999-0",
    ]
    .map(|name| cache.join(name));
    for dir in [&old, &new, &other] {
        fs::create_dir_all(dir).unwrap();
    }
    let long_ago = std::time::SystemTime::now() - 2 * ABANDONED;
    for dir in [&old, &other] {
        fs::File::open(dir).unwrap().set_modified(long_ago).unwrap();
    }
    remove_abandoned(&cache);
    assert_eq!(
        [&old, &new, &other].map(|dir| dir.exists()),
        [false, true, true]
    );
    fs::remove_dir_all(cache).unwrap();
}

#[test]
fn output_reads_only_regular_files_it_holds() {
    let dir = env::temp_dir().join(format!("bk-output-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("page.png"), b"png").unwrap();
    std::os::unix::fs::symlink(dir.join("page.png"), dir.join("link.png")).unwrap();
    let fifo =
        std::ffi::CString::new(dir.join("fifo.png").into_os_string().into_encoded_bytes()).unwrap();
    // SAFETY: `fifo` is a NUL-terminated path that outlives the call.
    assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);
    let output = Output(dir);
    assert_eq!(output.read("page.png").as_deref(), Some(&b"png"[..]));
    assert_eq!(output.read("link.png"), None);
    assert_eq!(output.read("fifo.png"), None);
}
