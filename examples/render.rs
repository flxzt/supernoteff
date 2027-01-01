// Imports
use anyhow::{Context, anyhow};
use std::fs;
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::Arc;
use supernoteff::note::{Background, Note, Page, Pen, PredictName, Trail};
use supernoteff::{A6X2_SIZE_PX, decode_run_length_encoded_image};
use vello_cpu::kurbo::Shape;
use vello_cpu::{kurbo, peniko};

const USAGE: &str = "Usage: cargo run --example render -- path/to/supernote.note out/dir/";

fn main() -> anyhow::Result<()> {
    let in_file = PathBuf::from(std::env::args().nth(1).expect(USAGE));
    let out_dir = PathBuf::from(std::env::args().nth(2).expect(USAGE));
    let bytes = fs::read(&in_file)?;

    let note = Note::parse(&bytes).map_err(|err| anyhow!("note parsing failed: {err:?}"))?;
    for (i, page) in (1_usize..).zip(note.pages.iter()) {
        println!("Rendering page {i:02}..",);

        let mut ctx = vello_cpu::RenderContext::new(A6X2_SIZE_PX.0, A6X2_SIZE_PX.1);
        if let Some((_, background)) = note
            .backgrounds
            .iter()
            .find(|(key, _)| page.style.starts_with(**key))
        {
            render_background(background, &mut ctx, A6X2_SIZE_PX)?;
        }
        render_page(page, &mut ctx)?;
        ctx.flush();

        let mut target = vello_cpu::Pixmap::new(A6X2_SIZE_PX.0, A6X2_SIZE_PX.1);
        let mut resources = vello_cpu::Resources::new();
        ctx.render(&mut target, &mut resources);

        let out = target.into_png()?;
        let out_file = out_dir.join(format!(
            "{}-page-{:02}.png",
            in_file
                .file_prefix()
                .context("note file has no prefix")?
                .to_string_lossy(),
            i
        ));
        fs::write(out_file, out)?
    }

    Ok(())
}

fn render_background<'input>(
    background: &Background<'input>,
    ctx: &mut vello_cpu::RenderContext,
    size: (u16, u16),
) -> anyhow::Result<()> {
    let state = ctx.save_current_state();
    let bounds = kurbo::Rect::new(0., 0., size.0 as f64, size.1 as f64);

    match background {
        Background::RLE(bytes) => {
            // decode run-length encoding and convert greyscale -> rgba
            let data = decode_run_length_encoded_image(bytes)
                .into_iter()
                .flat_map(|p| [p, p, p, 0xff])
                .collect();
            let pixmap = vello_cpu::Pixmap::from_parts(
                data,
                size.0,
                size.1,
                vello_cpu::PixelMetadata::default(),
            );
            ctx.set_paint(vello_cpu::Image {
                image: vello_cpu::ImageSource::Pixmap(Arc::new(pixmap)),
                sampler: peniko::ImageSampler::default(),
            });
            ctx.fill_rect(&bounds);
        }
        Background::PNG(bytes) => {
            let pixmap = vello_cpu::Pixmap::from_png(Cursor::new(bytes))?;
            ctx.set_paint(vello_cpu::Image {
                image: vello_cpu::ImageSource::Pixmap(Arc::new(pixmap)),
                sampler: peniko::ImageSampler::default(),
            });
            ctx.fill_rect(&bounds);
        }
    }

    ctx.restore_state(state);
    Ok(())
}

fn render_page<'input>(
    page: &Page<'input>,
    ctx: &mut vello_cpu::RenderContext,
) -> anyhow::Result<()> {
    let state = ctx.save_current_state();

    for trail in page.totalpath.iter().flat_map(|p| p.trails.iter()) {
        if trail.m_trail_status != 0x00
            || !matches!(
                trail.pen,
                Pen::Calligraphy | Pen::Needlepoint | Pen::Marker | Pen::Ink
            )
            || !matches!(
                trail.predict_name,
                PredictName::Freehand | PredictName::StraightLine
            )
        {
            continue;
        }
        render_trail(trail, ctx)?;
    }

    ctx.restore_state(state);
    Ok(())
}

fn render_trail<'input>(
    trail: &Trail<'input>,
    ctx: &mut vello_cpu::RenderContext,
) -> anyhow::Result<()> {
    let state = ctx.save_current_state();

    let thickness = trail.m_thickness as f64 / 100.;
    let brightness = trail.color.brightness();
    let color = peniko::Color::from_rgb8(brightness, brightness, brightness);
    let scale = (
        trail.m_redraw_width as f64 / trail.screen_width as f64,
        trail.m_redraw_height as f64 / trail.screen_height as f64,
    );
    let points = trail.m_points.iter().map(|p| {
        kurbo::Point::new(
            (trail.screen_width as f64 - p.x as f64) * scale.0,
            (p.y as f64) * scale.1,
        )
    });
    let points: Vec<(kurbo::Point, f64)> = if trail.pressures.len() == trail.m_points.len()
        && matches!(trail.pen, supernoteff::note::Pen::Ink)
    {
        points
            .zip(trail.pressures.iter())
            // Pressure calculation not yet completely correct
            .map(|(p, pressure)| {
                (
                    p,
                    (pressure.0 as f64 / supernoteff::A6X2_PRESSURE_RES as f64).sqrt(),
                )
            })
            .collect()
    } else {
        points.map(|p| (p, 1.)).collect()
    };

    ctx.set_paint(color);
    for points in points.windows(2) {
        let (start_point, start_pressure) = points[0];
        let (end_point, end_pressure) = points[1];
        let width = thickness * (start_pressure + end_pressure) * 0.5;
        let line = kurbo::Line::new(start_point, end_point);

        ctx.set_stroke(kurbo::Stroke::new(width));
        ctx.stroke_path(&line.into_path(0.1));
    }

    ctx.restore_state(state);
    Ok(())
}
