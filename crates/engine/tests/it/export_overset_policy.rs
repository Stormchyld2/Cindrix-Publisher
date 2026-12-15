//! A production export must not silently leave text out of the file: with `onOverset: "refuse"`
//! an export that would drop overset text fails and writes nothing; the default still warns.
use designcraft_engine::Session;
use serde_json::{Value, json};

fn session_with(text: &str) -> Session {
    let mut s = Session::new();
    s.execute("file.new", &json!({"pages": 1, "facingPages": false, "width": 300, "height": 200, "margins": 0})).unwrap();
    s.execute("frame.create", &json!({"rect": [20, 20, 280, 50], "content": "text", "text": text})).unwrap();
    s
}

const OVERSET: &str = "One short line.\nThis paragraph is far too long for the small frame and carries a legal notice that must not vanish from the exported file without anyone being told about it.\nAnd another paragraph.";

fn target(name: &str) -> String {
    std::env::temp_dir().join(format!("designcraft-overset-{}-{name}", std::process::id())).to_string_lossy().into_owned()
}

#[test]
fn refuse_writes_nothing_and_names_the_omitted_text() {
    let mut s = session_with(OVERSET);
    for (command, ext) in [("file.exportPdf", "pdf"), ("file.exportPptx", "pptx")] {
        let path = target(&format!("refused.{ext}"));
        let _ = std::fs::remove_file(&path);
        let err = s.execute(command, &json!({"path": path, "onOverset": "refuse"})).unwrap_err().to_string();
        assert!(err.contains("do not fit"), "{command}: {err}");
        assert!(!std::path::Path::new(&path).exists(), "{command} wrote a file despite refusing");
    }
    let err = s.execute("file.exportPng", &json!({"path": target("refused.png"), "onOverset": "refuse"})).unwrap_err().to_string();
    assert!(err.contains("do not fit"), "{err}");
}

#[test]
fn default_still_writes_the_file_and_warns() {
    let mut s = session_with(OVERSET);
    let path = target("warned.pdf");
    let r = s.execute("file.exportPdf", &json!({"path": path})).unwrap();
    let warned = r["warnings"].as_array().unwrap().iter().any(|w| w.as_str().is_some_and(|w| w.contains("do not fit")));
    assert!(warned, "{r}");
    assert!(std::path::Path::new(&path).exists());
    let _ = std::fs::remove_file(&path);
}

#[test]
fn refuse_does_not_block_text_that_fits_and_bad_values_are_rejected() {
    let mut s = session_with("Fits easily.");
    let path = target("fits.pdf");
    let r: Value = s.execute("file.exportPdf", &json!({"path": path, "onOverset": "refuse"})).unwrap();
    assert_eq!(r["pages"], json!(1));
    assert!(std::path::Path::new(&path).exists());
    let _ = std::fs::remove_file(&path);
    assert!(s.execute("file.exportPdf", &json!({"onOverset": "ignore"})).is_err());
}

#[test]
fn batch_and_book_exports_honour_the_policy() {
    // Batch: refused before any file is written.
    let mut s = session_with(OVERSET);
    let dir = std::env::temp_dir().join(format!("designcraft-overset-batch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let job = json!({"versions": [{"name": "Proof", "format": "pdf"}]});
    let err = s
        .execute("file.exportBatch", &json!({"job": job, "dir": dir.to_string_lossy(), "onOverset": "refuse"}))
        .unwrap_err()
        .to_string();
    assert!(err.contains("do not fit"), "{err}");
    assert!(!dir.exists(), "a refused batch wrote files");
    let r = s.execute("file.exportBatch", &json!({"job": job, "dir": dir.to_string_lossy()})).unwrap();
    assert!(!r["warnings"].as_array().unwrap().is_empty(), "the default still warns: {r}");
    let _ = std::fs::remove_dir_all(&dir);

    // Book: a chapter with overset text refuses the whole book and writes nothing.
    let root = std::env::temp_dir().join(format!("designcraft-overset-book-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let mut b = Session::new();
    b.execute("book.new", &json!({"path": root.join("B.dcbook").to_string_lossy()})).unwrap();
    for (name, text) in [("one", "Fits."), ("two", OVERSET)] {
        let mut c = session_with(text);
        c.execute("file.saveAs", &json!({"path": root.join(format!("{name}.designcraft")).to_string_lossy()})).unwrap();
        b.execute("book.add", &json!({"path": root.join(format!("{name}.designcraft")).to_string_lossy()})).unwrap();
    }
    let out = root.join("book.pdf");
    let err = b.execute("book.exportPdf", &json!({"path": out.to_string_lossy(), "onOverset": "refuse"})).unwrap_err().to_string();
    assert!(err.contains("two.designcraft") && err.contains("do not fit"), "{err}");
    assert!(!out.exists(), "a refused book export wrote a file");
    let r = b.execute("book.exportPdf", &json!({"path": out.to_string_lossy()})).unwrap();
    assert!(!r["warnings"].as_array().unwrap().is_empty(), "{r}");
    assert!(out.exists());
    let _ = std::fs::remove_dir_all(&root);
}
