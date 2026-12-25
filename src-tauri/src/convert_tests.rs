//! These run the real FFmpeg: every type we offer is made, checked and played through.

use super::*;
use crate::process::test_tools;

const GO: AtomicBool = AtomicBool::new(false);

fn ffmpeg(args: &[&str], to: &Path) {
    let mut command = test_tools().command("ffmpeg.exe");
    command.args(["-v", "error", "-y"]).args(args).arg(to);
    run(command, &GO, |_| {}).unwrap();
}

fn sample_video(folder: &Path) -> PathBuf {
    let path = folder.join("Clip & ukázka.mp4");
    // An odd-looking size on purpose: 4:4:4 color allows an odd width.
    let picture = ["-f", "lavfi", "-i", "testsrc2=size=241x161:rate=25:duration=1"];
    let sound = ["-f", "lavfi", "-i", "sine=frequency=650:duration=1"];
    let codecs = ["-c:v", "libx264", "-pix_fmt", "yuv444p", "-c:a", "aac"];
    ffmpeg(&[&picture[..], &sound[..], &codecs[..]].concat(), &path);
    path
}

/// The color of one spot in a picture or in the first frame of a video.
fn color_at(path: &Path, x: u32, y: u32) -> [u8; 3] {
    let mut command = test_tools().command("ffmpeg.exe");
    command.args(["-v", "error", "-i"]).arg(path);
    command.args(["-frames:v", "1", "-vf", &format!("format=rgb24,crop=1:1:{x}:{y}"), "-f", "rawvideo", "-"]);
    let out = command.output().unwrap().stdout;
    [out[0], out[1], out[2]]
}

fn plays(path: &Path) {
    let mut command = test_tools().command("ffmpeg.exe");
    command.args(["-v", "error", "-xerror", "-i"]).arg(path).args(["-f", "null", "-"]);
    run(command, &GO, |_| {}).unwrap_or_else(|problem| panic!("{} {problem:?}", path.display()));
}

#[test]
fn every_type_in_every_quality() {
    let dir = tempfile::tempdir().unwrap();
    let video = sample_video(dir.path());
    let song = dir.path().join("song.wav");
    ffmpeg(&["-f", "lavfi", "-i", "sine=duration=1"], &song);
    let photo = dir.path().join("photo.png");
    ffmpeg(&["-f", "lavfi", "-i", "color=c=0x1B66D3:size=123x81", "-frames:v", "1"], &photo);
    let sizes = [Quality::Small, Quality::Normal, Quality::Best];

    // One thread for each source and quality, so the whole table takes seconds.
    std::thread::scope(|scope| {
        for quality in sizes {
            for (path, formats) in [
                (&video, VIDEO_OUT),
                (&video, AUDIO_OUT),
                (&song, AUDIO_OUT),
                (&photo, PICTURE_OUT),
            ] {
                let folder = dir.path().join(format!("{quality:?}-{}-{}", formats[0], path.extension().unwrap().display()));
                scope.spawn(move || {
                    for format in formats {
                        let made = convert(&test_tools(), path, format, quality, &folder, &GO, |_| {})
                            .unwrap_or_else(|problem| panic!("{} to {format} {quality:?}: {problem:?}", path.display()));
                        assert_eq!(made.file_stem(), path.file_stem());
                        assert_eq!(extension(&made), *format);
                        if *format == "pdf" {
                            let data = fs::read(&made).unwrap();
                            assert!(data.starts_with(b"%PDF-1.4") && data.ends_with(b"%%EOF\n"));
                            continue;
                        }
                        let info = look_at(&test_tools(), &made, &GO).unwrap();
                        assert_eq!(info.audio_codec.is_some(), formats != PICTURE_OUT && *format != "gif", "{format}");
                        assert_eq!(info.video_codec.is_some(), !AUDIO_OUT.contains(format), "{format}");
                        plays(&made);
                    }
                    assert_eq!(fs::read_dir(&folder).unwrap().count(), formats.len(), "no leftovers");
                });
            }
        }
    });
}

#[test]
fn every_input_type_we_accept_opens() {
    let dir = tempfile::tempdir().unwrap();
    let video = sample_video(dir.path());
    let out = dir.path().join("out");
    // The types FFmpeg can also write. The rest (heic, amr, ape, vob...) can only be read.
    for ext in ["wmv", "mpg", "mts", "m2ts", "3gp", "vob", "mkv", "gif"] {
        let path = dir.path().join(format!("in.{ext}"));
        let input = video.to_str().unwrap();
        ffmpeg(&["-i", input, "-pix_fmt", if ext == "gif" { "rgb8" } else { "yuv420p" }, "-vf", "scale=352:288", "-ar", "44100", "-c:a", if ext == "3gp" { "aac" } else { "mp2" }], &path);
        plays(&convert(&test_tools(), &path, "mp4", Quality::Normal, &out, &GO, |_| {}).unwrap());
    }
}

#[test]
fn see_through_pictures_get_a_white_back() {
    let dir = tempfile::tempdir().unwrap();
    let logo = dir.path().join("logo.png");
    // Left half red, right half see-through with black hidden under it.
    ffmpeg(&["-f", "lavfi", "-i", "color=black@0:size=80x40,format=rgba,drawbox=w=40:h=40:c=red:t=fill:replace=1", "-frames:v", "1"], &logo);
    for format in ["jpg", "bmp", "avif"] {
        let made = convert(&test_tools(), &logo, format, Quality::Best, dir.path(), &GO, |_| {}).unwrap();
        let (red, back) = (color_at(&made, 10, 20), color_at(&made, 70, 20));
        assert!(red[0] > 220 && red[1] < 40, "{format} {red:?}");
        assert!(back.iter().all(|value| *value > 240), "{format} {back:?}");
    }
}

#[test]
fn names_with_strange_signs_work() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["100%d {draft}.png", "-start [x] 'q'.png", "日本 🎵.png"] {
        let path = dir.path().join(name);
        let plain = dir.path().join("plain.png");
        ffmpeg(&["-f", "lavfi", "-i", "color=red:size=20x20", "-frames:v", "1"], &plain);
        fs::rename(&plain, &path).unwrap();
        let made = convert(&test_tools(), &path, "jpg", Quality::Normal, dir.path(), &GO, |_| {}).unwrap();
        assert_eq!(made, path.with_extension("jpg"));
    }
}

#[test]
fn best_copies_a_video_that_already_fits() {
    let dir = tempfile::tempdir().unwrap();
    let recording = dir.path().join("recording.mkv");
    let picture = "testsrc2=size=320x240:rate=25:duration=2";
    ffmpeg(&["-f", "lavfi", "-i", picture, "-f", "lavfi", "-i", "sine=duration=2", "-pix_fmt", "yuv420p", "-c:v", "libx264", "-c:a", "aac"], &recording);
    let source = look_at(&test_tools(), &recording, &GO).unwrap();
    let args = |quality| ffmpeg_args(Kind::Video, "mp4", quality, &source).join(" ");
    assert!(args(Quality::Best).contains("-c:v copy") && args(Quality::Best).contains("-c:a copy"));
    assert!(args(Quality::Normal).contains("libx264"));
    plays(&convert(&test_tools(), &recording, "mp4", Quality::Best, dir.path(), &GO, |_| {}).unwrap());
}

#[test]
fn songs_keep_their_title_and_cover() {
    let dir = tempfile::tempdir().unwrap();
    let cover = dir.path().join("cover.jpg");
    ffmpeg(&["-f", "lavfi", "-i", "color=red:size=64x64", "-frames:v", "1"], &cover);
    let song = dir.path().join("song.flac");
    let cover = cover.to_str().unwrap();
    ffmpeg(&["-f", "lavfi", "-i", "sine=duration=1", "-i", cover, "-map", "0", "-map", "1", "-c:v", "copy", "-disposition:v", "attached_pic", "-metadata", "title=My Song"], &song);
    for format in ["mp3", "m4a"] {
        let made = convert(&test_tools(), &song, format, Quality::Normal, dir.path(), &GO, |_| {}).unwrap();
        let mut command = test_tools().command("ffprobe.exe");
        command.args(["-v", "error", "-show_entries", "format_tags=title:stream=codec_type", "-of", "csv=p=0"]).arg(made);
        let mut text = String::new();
        run(command, &GO, |line| text += line).unwrap();
        assert!(text.contains("My Song") && text.contains("video"), "{format}: {text}");
    }
}

#[test]
fn hdr_video_becomes_normal_color() {
    let dir = tempfile::tempdir().unwrap();
    let phone = dir.path().join("phone.mov");
    let tags = ["-color_primaries", "bt2020", "-color_trc", "arib-std-b67", "-colorspace", "bt2020nc"];
    let picture = ["-f", "lavfi", "-i", "color=c=gray:size=320x240:duration=1,format=yuv420p10le"];
    let codec = ["-c:v", "libx265", "-x265-params", "log-level=error:colorprim=bt2020:transfer=arib-std-b67:colormatrix=bt2020nc"];
    ffmpeg(&[&picture[..], &codec[..], &tags[..]].concat(), &phone);
    assert!(look_at(&test_tools(), &phone, &GO).unwrap().hdr);
    for format in ["mp4", "gif"] {
        let made = convert(&test_tools(), &phone, format, Quality::Normal, dir.path(), &GO, |_| {}).unwrap();
        assert!(!look_at(&test_tools(), &made, &GO).unwrap().hdr);
        plays(&made);
    }
}

#[test]
fn says_plainly_what_is_wrong() {
    let dir = tempfile::tempdir().unwrap();
    let silent = dir.path().join("silent.mp4");
    ffmpeg(&["-f", "lavfi", "-i", "color=red:size=64x64:duration=1"], &silent);
    let broken = dir.path().join("broken.mp4");
    fs::write(&broken, "not a video").unwrap();
    let text = |path: &Path, format: &str| {
        convert(&test_tools(), path, format, Quality::Normal, dir.path(), &GO, |_| {}).unwrap_err().text
    };
    assert_eq!(text(&silent, "mp3"), "This file has no sound in it.");
    assert_eq!(text(&broken, "mp3"), "This file could not be converted. It may be damaged.");
    assert_eq!(text(&dir.path().join("gone.mp4"), "mp3"), "The file is gone. Was it moved or renamed?");
    assert_eq!(text(&silent, "exe"), "This file can't become that type.");
}

fn frame_info(path: &Path) -> String {
    let mut command = test_tools().command("ffprobe.exe");
    command.args(["-v", "error", "-show_frames", "-show_format", "-of", "compact=p=0"]).arg(path);
    let mut text = String::new();
    run(command, &GO, |line| text += line).unwrap();
    text
}

#[test]
fn photos_stand_upright_and_lose_their_private_data() {
    let dir = tempfile::tempdir().unwrap();
    let plain = dir.path().join("plain.jpg");
    ffmpeg(&["-f", "lavfi", "-i", "color=red:size=80x40", "-frames:v", "1"], &plain);
    // The note a phone puts in a photo: "turn me 90 degrees" and the maker "SecretCam".
    let mut tiff = b"MM\0*\0\0\0\x08\0\x02".to_vec();
    tiff.extend(b"\x01\x0f\0\x02\0\0\0\x0a\0\0\0\x26"); // maker: 10 letters at byte 38
    tiff.extend(b"\x01\x12\0\x03\0\0\0\x01\0\x06\0\0"); // turn: 6
    tiff.extend(b"\0\0\0\0SecretCam\0");
    let data = fs::read(&plain).unwrap();
    let mut photo = data[..2].to_vec();
    photo.extend(b"\xff\xe1");
    photo.extend((tiff.len() as u16 + 8).to_be_bytes());
    photo.extend(b"Exif\0\0");
    photo.extend(&tiff);
    photo.extend(&data[2..]);
    let path = dir.path().join("photo.jpg");
    fs::write(&path, photo).unwrap();
    assert!(frame_info(&path).contains("EXIF"));

    for format in PICTURE_OUT {
        let made = convert(&test_tools(), &path, format, Quality::Normal, dir.path(), &GO, |_| {}).unwrap();
        assert!(!fs::read(&made).unwrap().windows(9).any(|part| part == b"SecretCam"), "{format}");
        if !matches!(*format, "pdf" | "ico") {
            assert_eq!(look_at(&test_tools(), &made, &GO).unwrap().size, (40, 80), "{format}");
            // FFmpeg lists the plain facts of every TIFF, such as its size, as EXIF.
            assert!(*format == "tiff" || !frame_info(&made).contains("EXIF"), "{format}");
        }
    }
}

/// Real phone photos are not in the project. To run this one:
/// `$env:ARMORI_HUB_PHOTOS = "folder with .heic files"; cargo test --lib -- --ignored phone`
#[test]
#[ignore]
fn phone_photos() {
    let out = tempfile::tempdir().unwrap();
    let folder = PathBuf::from(std::env::var_os("ARMORI_HUB_PHOTOS").expect("set ARMORI_HUB_PHOTOS"));
    let photos = fs::read_dir(folder).unwrap().flatten().map(|entry| entry.path());
    let photos: Vec<_> = photos.filter(|path| matches!(extension(path).as_str(), "heic" | "heif")).collect();
    assert!(!photos.is_empty());
    for photo in photos {
        for format in ["jpg", "png", "webp", "pdf"] {
            let made = convert(&test_tools(), &photo, format, Quality::Normal, out.path(), &GO, |_| {}).unwrap();
            if format != "pdf" {
                let size = look_at(&test_tools(), &made, &GO).unwrap().size;
                println!("{} to {format}: {size:?}", photo.display());
                assert!(size.0 > 1000 && !frame_info(&made).contains("EXIF"));
            }
        }
    }
}