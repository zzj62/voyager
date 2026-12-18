use super::*;
fn sample() -> Image {
    Arc::new(Frame {
        original: None,
        data: vec![0, 0, 255, 255, 255, 0, 0, 255],
        w: 2,
        h: 1,
        count: 1,
        full: true,
    })
}
#[test]
fn rotate_undo_redo() {
    let mut app = App {
        frame: Some(sample()),
        ..Default::default()
    };
    app.edit(21);
    assert_eq!(app.frame.as_ref().unwrap().h, 2);
    app.edit(30);
    assert_eq!(app.frame.as_ref().unwrap().w, 2);
    app.edit(31);
    for _ in 0..3 {
        app.edit(21)
    }
    assert_eq!(app.frame.unwrap().data, sample().data)
}
#[test]
fn anchor() {
    let mut app = App {
        area: rect(0., 0., 100., 100.),
        scale: 1.,
        ..Default::default()
    };
    app.magnify(2., 25., 50.);
    assert_eq!((app.dx, app.dy), (25., 0.));
    app.magnify(99., 50., 50.);
    assert_eq!(app.zoom, 32.)
}
#[test]
fn eviction() {
    let mut a = App::default();
    for n in 0..100 {
        a.receive((Key(PathBuf::from("a"), n, 180), true, Ok(sample())))
    }
    assert_eq!(a.cache.len(), 64);
    assert_eq!(a.cache[0].0 .1, 36)
}
#[test]
fn roundtrip() {
    init();
    let folder = std::env::temp_dir().join(format!("prueba-vista-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let (tx, rx) = worker(Arc::new(AtomicUsize::new(0)), || {});
    for name in ["á漢.png", "é.jpg", "roto.png"] {
        let path = folder.join(name);
        if name.starts_with("roto") {
            std::fs::write(&path, b"broken").unwrap()
        } else {
            save(&sample(), &path).unwrap()
        }
        tx.send((0, Key(path.clone(), 0, 0), false)).unwrap();
        let r = rx
            .recv_timeout(std::time::Duration::from_secs(5))
            .unwrap()
            .2;
        if name.starts_with("roto") {
            assert!(r.is_err())
        } else {
            let f = r.unwrap();
            assert_eq!((f.w, f.h), (2, 1));
            if name.ends_with("png") {
                assert_eq!(f.data, sample().data)
            }
        }
        std::fs::remove_file(path).unwrap()
    }
    std::fs::remove_dir(folder).unwrap()
}

#[test]
#[ignore = "requiere python tools/fixtures.py"]
fn documents() {
    let epoch = Arc::new(AtomicUsize::new(1));
    let frames =
        animation::read(std::path::Path::new("target/samples/anim.gif"), &epoch, 1).unwrap();
    assert!(frames.len() > 1);
    assert_ne!(frames[0].0.data, frames[1].0.data);
    let (tx, rx) = worker(epoch, || {});
    for page in [0, 1999] {
        let key = Key(
            std::path::absolute("target/samples/2000.pdf").unwrap(),
            page,
            0,
        );
        tx.send((1, key, false)).unwrap();
        let f = rx
            .recv_timeout(std::time::Duration::from_secs(8))
            .unwrap()
            .2
            .unwrap();
        assert_eq!(f.count, 2000);
        assert!(f.h >= 1590);
        if let Ok(text) = ocr(&f) {
            println!("OCR {text}");
            assert!(text.contains("Vista"))
        }
    }
}

#[test]
#[ignore = "requiere PDFium y los PDF de prueba"]
fn pdf_roundtrip() {
    let src = std::path::absolute("target/samples/2000.pdf").unwrap();
    let key = Key(src.clone(), 0, 0);
    assert_eq!(pdf::find(&key, "Página 3 de", || false), Some(2));
    assert!(pdf::bounded(&key, [0., 0., 1., 0.22])
        .unwrap()
        .contains("Vista Previa"));
    let path = std::env::temp_dir().join(format!("vista-test-{}.pdf", std::process::id()));
    pdf::export(&[(src.clone(), vec![1999, 0]), (src, vec![4])], &path).unwrap();
    let mut pdf = pdf::Reader::default();
    for (i, n) in [2000, 1, 5].iter().enumerate() {
        let k = Key(path.clone(), i as _, 180);
        assert_eq!(pdf.render(&k).unwrap().count, 3);
        assert!(pdf::text(&k).unwrap().contains(&format!("Página {n} de")))
    }
    drop(pdf);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn crop_history() {
    let mut a = App {
        frame: Some(sample()),
        tool: 5,
        area: rect(0., 0., 20., 10.),
        ink: vec![(20., 10.), (10., 0.)],
        ..Default::default()
    };
    a.edit(99);
    assert_eq!(a.frame.as_ref().unwrap().data, vec![255, 0, 0, 255]);
    a.edit(30);
    assert_eq!(a.frame.unwrap().w, 2)
}
#[test]
fn alpha_preserved() {
    for id in 70..=79 {
        let mut f = Frame {
            original: None,
            data: vec![0, 12, 22, 32],
            w: 1,
            h: 1,
            count: 1,
            full: true,
        };
        markup::adjust(&mut f, id);
        assert!(f.data.iter().all(|v| *v <= 32));
        assert_eq!(f.data[3], 32)
    }
}

#[test]
#[ignore = "ejecuta la ventana con un documento de prueba"]
fn interface() {
    unsafe { run().unwrap() }
}

#[test]
#[ignore = "requiere python tools/pdf_samples.py"]
fn protected_and_bookmarks() {
    let p = std::path::absolute("target/samples/pdf-tests/index.pdf").unwrap();
    let list = pdf::outline(&p).unwrap();
    assert_eq!(list.len(), 3);
    assert_eq!(list[2].1, 2);
    let p = std::path::absolute("target/samples/pdf-tests/protected.pdf").unwrap();
    let mut reader = pdf::Reader::default();
    let key = Key(p.clone(), 0, 180);
    assert!(reader.render(&key).is_none());
    assert!(pdf::needs_password());
    pdf::password(&p, "prueba".into());
    assert_eq!(reader.render(&key).unwrap().count, 3);
    pdf::clear_password();
}

#[test]
fn thousand_steps_both_ways() {
    let mut a = App {
        frame: Some(sample()),
        ..Default::default()
    };
    for _ in 0..1000 {
        a.edit(32)
    }
    for id in [30, 31] {
        for i in 1..=1000 {
            a.edit(id);
            assert_eq!(
                a.frame.as_ref().unwrap().data[0],
                if i % 2 == 1 { 255 } else { 0 }
            );
        }
    }
    a.edits.saved();
    a.dirty = false;
    a.edit(30);
    assert!(a.dirty);
    a.edit(31);
    assert!(!a.dirty);
    a.edit(30);
    a.edit(21);
    assert!(a.dirty);
    a.edit(31);
    assert_eq!(a.frame.as_ref().unwrap().h, 2);
    for _ in 0..1000 {
        a.edit(30)
    }
    assert_eq!(a.frame.unwrap().data, sample().data);
}
