//! Turns one video, sound or picture file into another type with FFmpeg.
//! The encoder settings and the PDF writer started out in QUANT (see licenses/QUANT-LICENSE.txt).

use std::fs;
use std::io::{Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use serde::{Deserialize, Serialize};

use crate::output;
use crate::process::{run, Problem, Tools, CANCELLED};

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Video,
    Audio,
    Picture,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    Small,
    Normal,
    Best,
}

const VIDEO_IN: &[&str] = &[
    "mp4", "mkv", "mov", "avi", "webm", "m4v", "wmv", "mpg", "mpeg", "ts", "mts", "m2ts", "3gp", "flv", "ogv", "vob",
    "mxf", "gif",
];
const AUDIO_IN: &[&str] = &[
    "mp3", "wav", "flac", "m4a", "aac", "opus", "ogg", "oga", "aiff", "aif", "wma", "ac3", "caf", "mp2", "amr", "ape",
    "mka",
];
const PICTURE_IN: &[&str] = &[
    "png", "jpg", "jpeg", "jfif", "webp", "heic", "heif", "avif", "bmp", "tif", "tiff", "ico", "tga", "ppm",
];
pub const VIDEO_OUT: &[&str] = &["mp4", "mov", "mkv", "webm", "avi", "gif", "m4v", "ts", "flv", "ogv"];
pub const AUDIO_OUT: &[&str] = &["mp3", "wav", "m4a", "flac", "ogg", "opus", "aac", "aiff", "wma", "ac3"];
pub const PICTURE_OUT: &[&str] = &["jpg", "png", "webp", "pdf", "ico", "avif", "bmp", "tiff", "tga"];

fn extension(path: &Path) -> String {
    path.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase()
}

/// What a file is, going by its name. `None` means we cannot convert it.
pub fn kind_of(path: &Path) -> Option<Kind> {
    let ext = extension(path);
    [(Kind::Video, VIDEO_IN), (Kind::Audio, AUDIO_IN), (Kind::Picture, PICTURE_IN)]
        .into_iter()
        .find(|(_, list)| list.contains(&ext.as_str()))
        .map(|(kind, _)| kind)
}

/// A video can also become a sound file. Sounds and pictures stay what they are.
fn allowed(kind: Kind, format: &str) -> bool {
    match kind {
        Kind::Video => VIDEO_OUT.contains(&format) || AUDIO_OUT.contains(&format),
        Kind::Audio => AUDIO_OUT.contains(&format),
        Kind::Picture => PICTURE_OUT.contains(&format),
    }
}

/// What FFprobe says about a file.
#[derive(Default, Debug)]
struct Source {
    seconds: f64,
    video_codec: Option<String>,
    pixels: String,
    hdr: bool,
    audio_codec: Option<String>,
    size: (u32, u32),
    /// iPhone photos (HEIC) are many small squares that belong together.
    tiles: bool,
}

fn look_at(tools: &Tools, path: &Path, cancel: &AtomicBool) -> Result<Source, Problem> {
    let mut command = tools.command("ffprobe.exe");
    command.args(["-v", "error", "-protocol_whitelist", "file,pipe", "-of", "json", "-show_entries"]);
    command.arg("format=duration:stream_group=type:stream=codec_type,codec_name,pix_fmt,color_transfer,width,height:stream_disposition=attached_pic");
    command.arg(path);
    let mut text = String::new();
    run(command, cancel, |line| text.push_str(line)).map_err(unreadable)?;
    let info: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
    let mut source = Source {
        seconds: info["format"]["duration"].as_str().and_then(|value| value.parse().ok()).unwrap_or(0.0),
        tiles: info["stream_groups"].as_array().into_iter().flatten().any(|group| group["type"] == "Tile Grid"),
        ..Source::default()
    };
    for stream in info["streams"].as_array().into_iter().flatten() {
        let codec = stream["codec_name"].as_str().unwrap_or("unknown").to_string();
        let is_cover = stream["disposition"]["attached_pic"] == 1;
        match stream["codec_type"].as_str() {
            Some("video") if !is_cover && source.video_codec.is_none() => {
                source.video_codec = Some(codec);
                source.pixels = stream["pix_fmt"].as_str().unwrap_or_default().into();
                source.hdr = matches!(stream["color_transfer"].as_str(), Some("arib-std-b67" | "smpte2084"));
                let side = |name: &str| stream[name].as_u64().unwrap_or(0) as u32;
                source.size = (side("width"), side("height"));
            }
            Some("audio") if source.audio_codec.is_none() => source.audio_codec = Some(codec),
            _ => {}
        }
    }
    Ok(source)
}

fn unreadable(problem: Problem) -> Problem {
    if problem.text == CANCELLED {
        return problem;
    }
    let lower = problem.detail.to_lowercase();
    let text = if lower.contains("no space left") {
        "The disk is full."
    } else if lower.contains("permission denied") {
        "Windows did not let me open this file. Another app may be using it."
    } else if lower.contains("no such file") {
        "The file is gone. Was it moved or renamed?"
    } else {
        "This file could not be converted. It may be damaged."
    };
    Problem { text: text.into(), detail: problem.detail }
}

/// Everything between FFmpeg's input and its output file.
fn ffmpeg_args(from: Kind, format: &str, quality: Quality, source: &Source) -> Vec<String> {
    let q = quality as usize;
    let mut args: Vec<&str> = Vec::new();
    let filter: String;
    let sound_rate = ["96k", "192k", "320k"][q];

    if AUDIO_OUT.contains(&format) {
        args.extend(["-map", "0:a:0"]);
        // Keep the cover of a song. A video has no cover, only its picture.
        if from == Kind::Audio && matches!(format, "mp3" | "m4a" | "flac") {
            args.extend(["-map", "0:v:0?", "-c:v", "copy", "-disposition:v:0", "attached_pic"]);
        }
        args.push("-c:a");
        match format {
            "wav" => args.push("pcm_s16le"),
            "aiff" => args.push("pcm_s16be"),
            "flac" => args.push("flac"),
            "ogg" => args.extend(["libvorbis", "-ac", "2", "-q:a", ["2", "5", "8"][q]]),
            "wma" => args.extend(["wmav2", "-ac", "2", "-b:a", ["64k", "128k", "192k"][q]]),
            "mp3" => args.extend(["libmp3lame", "-ac", "2", "-b:a", sound_rate]),
            "opus" => args.extend(["libopus", "-ac", "2", "-b:a", sound_rate]),
            "ac3" => args.extend(["ac3", "-ac", "2", "-b:a", sound_rate]),
            _ => args.extend(["aac", "-ac", "2", "-b:a", sound_rate]),
        }
    } else if from == Kind::Picture {
        // These types have no see-through parts, so put white behind them. Black is ugly.
        let on_white = matches!(format, "jpg" | "pdf" | "bmp" | "avif");
        filter = format!(
            "[{}]{NO_PRIVATE_DATA}{}[out]",
            if source.tiles { "0:g:0" } else { "0:v:0" },
            match format {
                _ if on_white => ",format=rgba,split[back][front];[back]drawbox=c=white:t=fill:replace=1[white];[white][front]overlay=format=auto",
                "ico" => ",scale=256:256:force_original_aspect_ratio=decrease,format=rgba,pad=256:256:(ow-iw)/2:(oh-ih)/2:color=black@0",
                _ => "",
            }
        );
        args.extend(["-filter_complex", &filter, "-map", "[out]", "-map_metadata", "-1", "-frames:v", "1"]);
        match format {
            "jpg" | "pdf" => args.extend(["-c:v", "mjpeg", "-q:v", ["10", "4", "2"][q], "-pix_fmt", "yuvj444p"]),
            "bmp" => args.extend(["-pix_fmt", "bgr24"]),
            "avif" => {
                args.extend(["-c:v", "libaom-av1", "-still-picture", "1", "-cpu-used", "6"]);
                args.extend(["-crf", ["38", "26", "15"][q], "-pix_fmt", "yuv444p"]);
            }
            "webp" => args.extend(["-c:v", "libwebp", "-quality", ["55", "82", "95"][q]]),
            "ico" => args.extend(["-c:v", "png"]),
            _ => {}
        }
        if !matches!(format, "avif" | "ico") {
            args.extend(["-f", "image2", "-update", "1"]);
        }
    } else if format == "gif" {
        let (fps, width) = [(10, 480), (15, 720), (20, 960)][q];
        filter = format!(
            "{}fps={fps},scale='min(iw,{width})':-1:flags=lanczos,split[a][b];[a]palettegen=stats_mode=single[p];[b][p]paletteuse=new=1",
            if source.hdr { HDR_TO_NORMAL } else { "" }
        );
        args.extend(["-map", "0:V:0", "-an", "-vf", &filter, "-loop", "0"]);
    } else {
        args.extend(["-map", "0:V:0", "-map", "0:a:0?"]);
        // Best quality is the original picture. When the new type can hold it as it is,
        // copying takes seconds instead of minutes and loses nothing.
        let holds_h264 = matches!(format, "mp4" | "mov" | "mkv" | "m4v" | "ts" | "flv");
        let copy = quality == Quality::Best && holds_h264;
        if copy && source.video_codec.as_deref() == Some("h264") && source.pixels == "yuv420p" {
            args.extend(["-c:v", "copy"]);
        } else {
            // Most video types need an even width and height.
            filter = format!("{}pad=ceil(iw/2)*2:ceil(ih/2)*2", if source.hdr { HDR_TO_NORMAL } else { "" });
            args.extend(["-vf", &filter, "-pix_fmt", "yuv420p"]);
            match format {
                "webm" => args.extend([
                    "-c:v", "libvpx-vp9", "-b:v", "0", "-crf", ["39", "31", "23"][q], "-row-mt", "1", "-cpu-used", "5",
                ]),
                "ogv" => args.extend(["-c:v", "libtheora", "-q:v", ["4", "7", "9"][q]]),
                "avi" => args.extend(["-c:v", "mpeg4", "-q:v", ["9", "5", "2"][q]]),
                _ => args.extend(["-c:v", "libx264", "-preset", "veryfast", "-crf", ["28", "21", "16"][q]]),
            }
        }
        match format {
            _ if copy && source.audio_codec.as_deref() == Some("aac") => args.extend(["-c:a", "copy"]),
            "webm" => args.extend(["-c:a", "libopus", "-ac", "2", "-b:a", sound_rate]),
            "ogv" => args.extend(["-c:a", "libvorbis", "-ac", "2", "-q:a", "5"]),
            "avi" => args.extend(["-c:a", "libmp3lame", "-ac", "2", "-b:a", sound_rate]),
            "flv" => args.extend(["-c:a", "aac", "-ac", "2", "-ar", "44100", "-b:a", sound_rate]),
            _ => args.extend(["-c:a", "aac", "-ac", "2", "-b:a", sound_rate]),
        }
        if matches!(format, "mp4" | "mov" | "m4v") {
            args.extend(["-movflags", "+faststart"]);
        }
        if format == "m4v" {
            args.extend(["-f", "mp4"]);
        }
    }
    args.into_iter().map(String::from).collect()
}

/// Takes out the camera, date and place that a photo carries. 31 is FFmpeg's number for
/// this data (AV_FRAME_DATA_EXIF); a test checks that it still is after an FFmpeg update.
const NO_PRIVATE_DATA: &str = "sidedata=mode=delete:type=31";

/// iPhones film in HDR. Without this step the colors look grey and washed out.
const HDR_TO_NORMAL: &str = "zscale=t=linear:npl=203,format=gbrpf32le,zscale=p=bt709,tonemap=hable:desat=0,zscale=t=bt709:m=bt709:r=tv,format=yuv420p,";

/// Converts `path` and returns the new file. `progress` gets 0 to 100.
pub fn convert(
    tools: &Tools,
    path: &Path,
    format: &str,
    quality: Quality,
    folder: &Path,
    cancel: &AtomicBool,
    mut progress: impl FnMut(f64),
) -> Result<PathBuf, Problem> {
    let kind = kind_of(path).ok_or("I can't convert this type of file.")?;
    if !allowed(kind, format) {
        return Err("This file can't become that type.".into());
    }
    let source = look_at(tools, path, cancel)?;
    if AUDIO_OUT.contains(&format) && source.audio_codec.is_none() {
        return Err("This file has no sound in it.".into());
    }
    if !AUDIO_OUT.contains(&format) && source.video_codec.is_none() {
        return Err("This file has no picture in it.".into());
    }

    let work = output::work_folder(folder)?;
    let mut input = path.to_path_buf();
    let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    if kind == Kind::Picture && name.contains(['%', '{']) {
        // FFmpeg reads these signs in a picture's name as "a numbered series".
        input = work.path().join(format!("in.{}", extension(path)));
        fs::copy(path, &input).map_err(|error| unreadable(Problem { detail: error.to_string(), ..Problem::default() }))?;
    }
    let made = work.path().join(format!("out.{}", if format == "pdf" { "jpg" } else { format }));

    let mut command = tools.command("ffmpeg.exe");
    command.args(["-nostdin", "-hide_banner", "-v", "error", "-n", "-progress", "pipe:1", "-nostats"]);
    command.args(["-protocol_whitelist", "file,pipe", "-i"]).arg(&input);
    command.args(ffmpeg_args(kind, format, quality, &source)).arg(&made);
    run(command, cancel, |line| {
        let done = line.strip_prefix("out_time_us=").and_then(|value| value.parse::<f64>().ok());
        if let Some(micros) = done.filter(|_| source.seconds > 0.0) {
            progress((micros / 1e6 / source.seconds * 100.0).clamp(0.0, 100.0));
        }
    })
    .map_err(unreadable)?;

    let made = if format == "pdf" {
        let page = work.path().join("page.pdf");
        let size = look_at(tools, &made, cancel)?.size;
        write_pdf(&made, size, &page).map_err(|error| Problem {
            text: "The PDF could not be written.".into(),
            detail: error.to_string(),
        })?;
        page
    } else {
        made
    };
    output::deliver(&made, folder, &name)
}

/// One picture on one A4 page, as big as it fits.
fn write_pdf(jpg: &Path, (width, height): (u32, u32), to: &Path) -> std::io::Result<()> {
    let (page_w, page_h) = if width > height { (842.0, 595.0) } else { (595.0, 842.0) };
    let scale = f64::min(page_w / f64::from(width), page_h / f64::from(height));
    let (w, h) = (f64::from(width) * scale, f64::from(height) * scale);
    let draw = format!("q {w:.4} 0 0 {h:.4} {:.4} {:.4} cm /Photo Do Q\n", (page_w - w) / 2.0, (page_h - h) / 2.0);
    let mut picture = fs::File::open(jpg)?;
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_string(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {page_w} {page_h}] /Resources << /XObject << /Photo 5 0 R >> >> /Contents 4 0 R >>"),
        format!("<< /Length {} >>\nstream\n{draw}endstream", draw.len()),
        format!("<< /Type /XObject /Subtype /Image /Width {width} /Height {height} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream", picture.metadata()?.len()),
    ];
    let mut out = fs::File::create_new(to)?;
    let mut offsets = Vec::new();
    out.write_all(b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n")?;
    for (index, object) in objects.iter().enumerate() {
        offsets.push(out.stream_position()?);
        writeln!(out, "{} 0 obj\n{object}", index + 1)?;
        if index == 4 {
            std::io::copy(&mut picture, &mut out)?;
            writeln!(out, "\nendstream")?;
        }
        writeln!(out, "endobj")?;
    }
    let table = out.stream_position()?;
    writeln!(out, "xref\n0 6\n0000000000 65535 f ")?;
    for offset in offsets {
        writeln!(out, "{offset:010} 00000 n ")?;
    }
    writeln!(out, "trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{table}\n%%EOF")
}

#[cfg(test)]
#[path = "convert_tests.rs"]
mod tests;
