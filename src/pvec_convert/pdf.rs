use libviprs::cad::CadSource;
use libviprs::pvec::pdf_image::PdfImageOptions;
use libviprs::pvec::pdf_vector::PdfVectorLimits;
use libviprs::pvec_convert::{PdfConversion, PdfConvertError};

use super::ConvertArgs;
use super::imp::{drop_staged, explain, identity_input, identity_line, publish_staged};
use crate::operational_error;
use crate::pipeline::{EXIT_INTERRUPTED, install_sigint};

pub(super) fn run(args: &ConvertArgs) {
    let page = args.pdf.page.unwrap_or(1);
    let mut limits = PdfVectorLimits::default();
    let mut images = PdfImageOptions::default();
    if let Some(n) = args.pdf.max_images {
        limits.max_images = n;
        images.max_images = n;
    }
    if let Some(n) = args.pdf.max_image_bytes {
        limits.max_image_bytes = n;
        images.max_image_bytes = n;
    }
    if let Some(n) = args.pdf.max_image_stream_bytes {
        limits.max_image_stream_bytes = n;
    }
    if let Some(n) = args.pdf.max_image_pixels {
        images.max_image_pixels = n;
    }
    if let Some(n) = args.pdf.max_pixels_per_image {
        images.max_pixels = n;
    }

    let identity = identity_input(args);
    let created = !args.out_dir.exists();
    if let Err(e) = std::fs::create_dir_all(&args.out_dir) {
        operational_error(&format!("cannot create {}: {e}", args.out_dir.display()));
    }
    let stem = args.stem.clone().unwrap_or_else(|| {
        args.drawing
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default()
    });
    let dest = args.out_dir.join(format!("{stem}.pvec"));
    let staged = args
        .out_dir
        .join(format!(".{stem}.{}.pvec", std::process::id()));
    let fail = |message: &str| -> ! {
        drop_staged(&staged);
        if created {
            let _ = std::fs::remove_dir(&args.out_dir);
        }
        operational_error(message)
    };

    let mut conversion = PdfConversion::new(CadSource::Path(&args.drawing), &staged)
        .page(page as usize)
        .limits(limits)
        .image_options(images)
        .cancel(install_sigint());
    if let Some(label) = &args.source_revision {
        conversion = conversion.source_revision(label);
    }
    if let Some(previous) = identity {
        conversion = conversion.identity(previous);
    }
    let converted = conversion.convert();
    let out = match converted {
        Ok(out) => out,
        Err(PdfConvertError::Cancelled) => {
            drop_staged(&staged);
            std::process::exit(EXIT_INTERRUPTED)
        }
        Err(e) => fail(&explain(&e, true, args.previous.as_deref())),
    };

    let refused = out
        .report
        .pdf
        .as_ref()
        .map(|p| p.images_refused.clone())
        .unwrap_or_default();
    if cfg!(not(feature = "jbig2"))
        && refused
            .keys()
            .any(|k| k.starts_with("filter-not-enabled:JBIG2"))
    {
        fail(&format!(
            "page {page} has JBIG2 image streams and this build has no decoder for them; rebuild with `--features jbig2`"
        ));
    }
    if let Err(e) = publish_staged(&staged, &dest, out.id_map.as_deref()) {
        fail(&e);
    }
    let name = dest.file_name().map_or_else(
        || dest.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    eprintln!(
        "page {page}  written  {name} ({} entities, {} rasters)",
        out.written, out.rasters
    );
    if out.id_map.is_some() {
        eprintln!("page {page}  id map   {name}.idmap");
    }
    if let Some(identity) = &out.report.identity {
        eprintln!("page {page}  {}", identity_line(identity));
    }
    if !refused.is_empty() {
        let list: Vec<String> = refused.iter().map(|(k, n)| format!("{k} x{n}")).collect();
        eprintln!("images left out: {}", list.join(", "));
    }
}
