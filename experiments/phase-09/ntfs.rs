use std::{
    env,
    fs::{self, File},
    io::Write,
    process::{Command, exit},
};
fn main() {
    let a: Vec<_> = env::args().collect();
    if a.len() > 1 {
        let cut = |n: u8| {
            if a[1] == n.to_string() {
                exit(71)
            }
        };
        cut(0);
        let mut f = File::create_new("stage").unwrap();
        cut(1);
        f.write_all(b"ne").unwrap();
        cut(2);
        f.write_all(b"w").unwrap();
        cut(3);
        f.sync_all().unwrap();
        drop(f);
        cut(4);
        match a[1].as_str() {
            "5" => {
                fs::write("dest", "other").unwrap();
            }
            "6" => exit(71),
            "7" => {
                let mut m = fs::metadata("dest").unwrap().permissions();
                m.set_readonly(true);
                fs::set_permissions("dest", m).unwrap();
                assert!(fs::rename("stage", "dest").is_err());
                exit(71)
            }
            "8" => {
                use std::os::windows::fs::OpenOptionsExt;
                let _lock = File::options()
                    .read(true)
                    .share_mode(0)
                    .open("dest")
                    .unwrap();
                assert!(fs::rename("stage", "dest").is_err());
                exit(71)
            }
            _ => {}
        }
        if fs::read("dest").unwrap() != b"old" {
            exit(71)
        }
        fs::rename("stage", "dest").unwrap();
        cut(9);
        assert_eq!(fs::read("dest").unwrap(), b"new");
        cut(10);
        fs::write("ack", "yes").unwrap();
        cut(11);
        panic!()
    }
    for i in 0..12 {
        let d = i.to_string();
        fs::create_dir(&d).unwrap();
        let dest = format!("{d}/dest");
        let draft = format!("{d}/draft");
        fs::write(&draft, b"new").unwrap();
        fs::write(&dest, b"old").unwrap();
        assert_eq!(
            Command::new(env::current_exe().unwrap())
                .current_dir(&d)
                .arg(&d)
                .status()
                .unwrap()
                .code(),
            Some(71)
        );
        for _ in 0..2 {
            assert_eq!(fs::read(&draft).unwrap(), b"new");
            assert_eq!(
                fs::read(&dest).unwrap(),
                if i == 5 {
                    "other"
                } else if i < 9 {
                    "old"
                } else {
                    "new"
                }
                .as_bytes()
            );
            assert_eq!(
                fs::metadata(&dest).unwrap().permissions().readonly(),
                i == 7
            );
        }
    }
    println!("12 child exits, 24 observations ok")
}
