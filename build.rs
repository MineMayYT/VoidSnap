use std::{env, fs, path::PathBuf};
fn main() {
    println!("cargo:rerun-if-changed=icons");
    println!("cargo:rerun-if-changed=app.manifest");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let mut table = String::from("pub fn glyph(name:&str)->&'static [u8]{match name{");
    let mut ico = vec![0, 0, 1, 0, 5, 0];
    let mut images = vec![];
    for entry in fs::read_dir("icons").unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_stem().unwrap().to_str().unwrap();
        let svg = fs::read_to_string(&path)
            .unwrap()
            .replace("2.75\" stroke-linecap", "1.85\" stroke-linecap");
        let tree = resvg::usvg::Tree::from_str(&svg, &Default::default()).unwrap();
        let render = |n: u32| {
            let mut p = resvg::tiny_skia::Pixmap::new(n, n).unwrap();
            let s = n as f32 / 24.;
            resvg::render(
                &tree,
                resvg::tiny_skia::Transform::from_scale(s, s),
                &mut p.as_mut(),
            );
            p
        };
        let data = render(48);
        fs::write(
            out.join(name),
            data.data()
                .chunks_exact(4)
                .map(|p| p[3])
                .collect::<Vec<_>>(),
        )
        .unwrap();
        table += &format!("{name:?}=>include_bytes!(concat!(env!(\"OUT_DIR\"),\"/{name}\")),");
        if name == "voidsnap" {
            for n in [16, 24, 32, 48, 256] {
                let mut img = render(n);
                for (i, p) in img.data_mut().chunks_exact_mut(4).enumerate() {
                    let x = (i as u32 % n) as f32 / n as f32;
                    let y = (i as u32 / n) as f32 / n as f32;
                    if ((x - 0.5).abs() - 0.28)
                        .max(0.)
                        .hypot(((y - 0.5).abs() - 0.28).max(0.))
                        < 0.22
                    {
                        p[3] = 255;
                    }
                }
                let png = img.encode_png().unwrap();
                ico.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
                ico.extend((png.len() as u32).to_le_bytes());
                ico.extend((86 + images.len() as u32).to_le_bytes());
                images.extend(png);
            }
        }
    }
    ico.extend(images);
    let icon = out.join("voidsnap.ico");
    fs::write(&icon, ico).unwrap();
    table += "_=>&[]}}";
    fs::write(out.join("icons.rs"), table).unwrap();
    winresource::WindowsResource::new()
        .set_icon(icon.to_str().unwrap())
        .set_manifest_file("app.manifest")
        .set("ProductName", "VoidSnap")
        .set("FileDescription", "VoidSnap desktop capture")
        .compile()
        .unwrap();
}
