//! Integration tests covering all 20 supported extensions, Korean encodings,
//! negative/corrupt resilience, zip-bomb guard, and `extraction_cache` persistence.

use encoding_rs::EUC_KR;
use folderpilot_core::{
    cancel::CancelToken,
    events::NoopProgressSink,
    extractor::{
        ExtractionLimits, ExtractionStatus, SUPPORTED_EXTENSIONS, extract_batch, extract_file,
    },
    models::ScanOptions,
    platform::LocalFileSystem,
    scanner::scan_directory,
    storage::{Database, ExtractionRepository, ScanRepository},
};
use lopdf::{Document, Object, Stream, dictionary};
use std::{fs::File, io::Write, path::Path};
use zip::{ZipWriter, write::SimpleFileOptions};

fn write_zip_entries(
    path: &Path,
    entries: &[(&str, &str)],
) -> Result<(), Box<dyn std::error::Error>> {
    let file = File::create(path)?;
    let mut writer = ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, content) in entries {
        writer.start_file(*name, opts)?;
        writer.write_all(content.as_bytes())?;
    }
    writer.finish()?;
    Ok(())
}

fn write_minimal_pdf(path: &Path, text: Option<&str>) -> Result<(), Box<dyn std::error::Error>> {
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
    });
    let resources_id = doc.add_object(dictionary! {
        "Font" => dictionary! { "F1" => font_id },
    });

    let content_bytes = match text {
        Some(t) => format!("BT /F1 12 Tf 72 720 Td ({t}) Tj ET").into_bytes(),
        None => Vec::new(),
    };
    let content_id = doc.add_object(Stream::new(dictionary! {}, content_bytes));
    let page_id = doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "Contents" => content_id,
        "Resources" => resources_id,
        "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
    });
    let pages = dictionary! {
        "Type" => "Pages",
        "Kids" => vec![page_id.into()],
        "Count" => 1,
    };
    doc.objects.insert(pages_id, Object::Dictionary(pages));
    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    doc.trailer.set("Root", catalog_id);
    doc.save(path)?;
    Ok(())
}

#[test]
fn extracts_all_20_supported_extensions() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let dir = temp.path();
    let limits = ExtractionLimits::default();

    // 1. PDF
    write_minimal_pdf(
        &dir.join("driver.pdf"),
        Some("Embedded Linux Kernel Driver"),
    )?;
    // 2. DOCX
    write_zip_entries(
        &dir.join("spec.docx"),
        &[
            (
                "docProps/core.xml",
                r#"<cp:coreProperties><dc:title>Hardware Design</dc:title></cp:coreProperties>"#,
            ),
            (
                "word/document.xml",
                r#"<w:document><w:body><w:p><w:r><w:t>PCB schematic layout guide</w:t></w:r></w:p></w:body></w:document>"#,
            ),
        ],
    )?;
    // 3. XLSX
    write_zip_entries(
        &dir.join("bom.xlsx"),
        &[
            (
                "xl/workbook.xml",
                r#"<workbook><sheets><sheet name="BOM_List" sheetId="1"/></sheets></workbook>"#,
            ),
            (
                "xl/sharedStrings.xml",
                r#"<sst><si><t>Capacitor Resistor Inductor</t></si></sst>"#,
            ),
        ],
    )?;
    // 4. PPTX
    write_zip_entries(
        &dir.join("deck.pptx"),
        &[(
            "ppt/slides/slide1.xml",
            r#"<p:sld><p:cSld><p:spTree><p:sp><p:txBody><a:p><a:r><a:t>Quarterly Architecture Review</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld></p:sld>"#,
        )],
    )?;
    // 5-20. Text, markup, config, and source code
    let text_fixtures: &[(&str, &str)] = &[
        ("note.txt", "리눅스 커널 디바이스 트리 메모"),
        ("readme.md", "# Embedded Linux\nYocto build notes"),
        ("data.csv", "topic,count\nEmbedded,12\nHardware,8"),
        ("app.ini", "[database]\npath=folderpilot.db"),
        (
            "index.html",
            "<html><head><title>Portal</title><script>var secret=1;</script></head><body><h1>Dashboard</h1><p>Local report</p></body></html>",
        ),
        (
            "page.htm",
            "<html><body><p>Legacy html page</p></body></html>",
        ),
        ("config.xml", "<root><item>MotorController</item></root>"),
        ("meta.json", r#"{"title":"Firmware","target":"stm32"}"#),
        ("pipeline.yaml", "stage: build\ncompiler: rustc"),
        ("settings.yml", "mode: offline\nlanguage: ko-KR"),
        (
            "driver.c",
            "#include <linux/module.h>\n// GPIO driver init\nstatic int gpio_init(void) { return 0; }",
        ),
        ("driver.h", "#define GPIO_PIN 12\nint gpio_init(void);"),
        (
            "engine.cpp",
            "#include <vector>\n// Signal processor\nclass Filter {};",
        ),
        ("engine.hpp", "class Filter { public: void run(); };"),
        (
            "main.rs",
            "use std::path::Path;\n/// Scanner entry point\npub fn scan_all() {}",
        ),
        (
            "train.py",
            "import numpy as np\n# Classification helper\ndef classify_docs(): pass",
        ),
    ];
    for (name, body) in text_fixtures {
        std::fs::write(dir.join(name), body)?;
    }

    assert_eq!(SUPPORTED_EXTENSIONS.len(), 20);

    let expectations: &[(&str, &str)] = &[
        ("driver.pdf", "Embedded Linux"),
        ("spec.docx", "PCB schematic"),
        ("bom.xlsx", "Capacitor"),
        ("deck.pptx", "Architecture Review"),
        ("note.txt", "리눅스 커널"),
        ("readme.md", "Yocto"),
        ("data.csv", "Embedded"),
        ("app.ini", "folderpilot.db"),
        ("index.html", "Dashboard"),
        ("page.htm", "Legacy html"),
        ("config.xml", "MotorController"),
        ("meta.json", "stm32"),
        ("pipeline.yaml", "rustc"),
        ("settings.yml", "offline"),
        ("driver.c", "linux/module.h"),
        ("driver.h", "GPIO_PIN"),
        ("engine.cpp", "Signal processor"),
        ("engine.hpp", "Filter"),
        ("main.rs", "scan_all"),
        ("train.py", "classify_docs"),
    ];

    for (name, expected_substr) in expectations {
        let res = extract_file(&dir.join(name), &limits);
        assert_eq!(
            res.status,
            ExtractionStatus::Ok,
            "expected OK for {name}, got {:?} ({:?})",
            res.status,
            res.error
        );
        assert!(
            res.text.contains(expected_substr),
            "expected '{expected_substr}' in extracted text for {name}, got: {}",
            res.text
        );
    }

    // HTML script body must be stripped.
    let html_res = extract_file(&dir.join("index.html"), &limits);
    assert!(!html_res.text.contains("secret=1"));
    Ok(())
}

#[test]
fn handles_negative_corrupt_encoding_and_zip_bomb_safely() -> Result<(), Box<dyn std::error::Error>>
{
    let temp = tempfile::tempdir()?;
    let dir = temp.path();
    let limits = ExtractionLimits::default();

    // Unsupported format
    std::fs::write(dir.join("unknown.dat"), b"raw bytes")?;
    assert_eq!(
        extract_file(&dir.join("unknown.dat"), &limits).status,
        ExtractionStatus::Unsupported
    );

    // 0-byte file
    std::fs::write(dir.join("empty.txt"), b"")?;
    assert_eq!(
        extract_file(&dir.join("empty.txt"), &limits).status,
        ExtractionStatus::NoText
    );

    // Binary disguised as .txt
    std::fs::write(dir.join("fake.txt"), [0u8, 1, 0, 0, 2, 0, 3, 0, 0, 4])?;
    assert_eq!(
        extract_file(&dir.join("fake.txt"), &limits).status,
        ExtractionStatus::Error
    );

    // Corrupt PDF and DOCX
    std::fs::write(dir.join("broken.pdf"), b"%PDF-1.4 garbage")?;
    assert_eq!(
        extract_file(&dir.join("broken.pdf"), &limits).status,
        ExtractionStatus::Error
    );
    std::fs::write(dir.join("broken.docx"), b"not a zip archive")?;
    assert_eq!(
        extract_file(&dir.join("broken.docx"), &limits).status,
        ExtractionStatus::Error
    );

    // Image-only / blank PDF -> NoText
    write_minimal_pdf(&dir.join("blank.pdf"), None)?;
    assert_eq!(
        extract_file(&dir.join("blank.pdf"), &limits).status,
        ExtractionStatus::NoText
    );

    // Korean CP949 text file
    let (cp949, _, _) = EUC_KR.encode("프로젝트 회의록 임베디드 보드 점검");
    std::fs::write(dir.join("korean_cp949.txt"), cp949)?;
    let kr_res = extract_file(&dir.join("korean_cp949.txt"), &limits);
    assert_eq!(kr_res.status, ExtractionStatus::Ok);
    assert!(kr_res.text.contains("회의록"));

    // Oversized file limit
    let small_limits = ExtractionLimits {
        max_file_bytes: 16,
        ..Default::default()
    };
    std::fs::write(dir.join("big.txt"), "x".repeat(64))?;
    assert_eq!(
        extract_file(&dir.join("big.txt"), &small_limits).status,
        ExtractionStatus::TooLarge
    );

    // Zip-bomb ratio guard (highly compressible payload)
    let bomb_docx = dir.join("bomb.docx");
    let huge_xml = format!(
        "<w:document><w:t>{}</w:t></w:document>",
        "A".repeat(1024 * 1024)
    );
    write_zip_entries(&bomb_docx, &[("word/document.xml", &huge_xml)])?;
    let tight_zip_limits = ExtractionLimits {
        max_zip_uncompressed_bytes: 256 * 1024,
        max_zip_ratio: 5,
        ..Default::default()
    };
    let bomb_res = extract_file(&bomb_docx, &tight_zip_limits);
    assert_eq!(bomb_res.status, ExtractionStatus::Error);
    assert!(
        bomb_res
            .error
            .as_deref()
            .is_some_and(|m| m.contains("zip bomb")),
        "expected zip bomb error, got {:?}",
        bomb_res.error
    );

    Ok(())
}

#[test]
fn batch_extraction_isolates_errors_and_updates_cache() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    std::fs::write(temp.path().join("good.md"), "# Kernel\nLinux driver")?;
    std::fs::write(temp.path().join("bad.pdf"), b"corrupt")?;
    std::fs::write(temp.path().join("skip.bin"), b"\x01\x02\x03")?;

    let opts = ScanOptions {
        move_unit_mode: folderpilot_core::config::MoveUnitMode::SmartUnit,
        rerun_mode: folderpilot_core::config::RerunMode::Incremental,
        reclassify_resources_on_rerun: true,
        include_hidden: false,
        exclude_patterns: vec![],
    };

    let scan = scan_directory(
        "job_ext",
        temp.path(),
        &opts,
        &LocalFileSystem,
        &CancelToken::new(),
        &NoopProgressSink,
    )?;

    let extracted = extract_batch(
        "job_ext",
        &scan.items,
        &ExtractionLimits::default(),
        &CancelToken::new(),
        &NoopProgressSink,
    );
    assert_eq!(extracted.len(), 3);

    let db = Database::open_in_memory()?;
    ScanRepository::new(&db).save_scan_output(&scan)?;

    let to_save: Vec<_> = scan
        .items
        .iter()
        .zip(extracted.iter())
        .map(|(s, e)| (s.clone(), e.clone(), None))
        .collect();
    let ext_repo = ExtractionRepository::new(&db);
    ext_repo.save_batch(&to_save)?;

    let good_item = scan
        .items
        .iter()
        .find(|i| i.name == "good.md")
        .ok_or("missing good.md")?;
    let cached = ext_repo.get_cached(&ExtractionRepository::cache_key(good_item))?;
    assert_eq!(cached.map(|c| c.status), Some(ExtractionStatus::Ok));

    let reloaded = ScanRepository::new(&db).query_items(&scan.session.id, 1, 20, None)?;
    let bad_reloaded = reloaded
        .items
        .iter()
        .find(|i| i.name == "bad.pdf")
        .ok_or("missing bad.pdf")?;
    assert_eq!(bad_reloaded.extraction_status, "ERROR");

    Ok(())
}
