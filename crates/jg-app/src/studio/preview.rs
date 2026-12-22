//! Small project images projected onto the easel and CRT in the room render.
use std::io::Cursor;
use std::sync::Arc;

use gpui_kit::{Context, ParentElement as _, RenderImage, Styled as _, Window, div, img, px};
use image::{ImageFormat, ImageReader, Limits, Rgba, RgbaImage, imageops};
use jg_protocol::jg_domain::common::RelPath;

use super::{RoomLayout, StudioView};

#[derive(Clone, Copy)]
enum Surface {
    Canvas,
    Monitor,
}

#[derive(Default)]
pub(super) struct Preview {
    key: Option<(RelPath, String, bool)>,
    image: Option<Arc<RenderImage>>,
}

impl StudioView {
    pub(super) fn refresh_previews(
        &mut self,
        dark: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = self.state.read(cx);
        let Some(model) = &state.project else { return };
        let project = model.read(cx);
        let id = project.id.clone();
        let source = state.source.clone();
        let files = [project.studio_artwork(), project.studio_game_preview()];
        for (index, file) in files.into_iter().enumerate() {
            let surface = [Surface::Canvas, Surface::Monitor][index];
            let key = file.map(|(path, revision)| (path, revision, dark));
            let preview = &mut self.previews[index];
            if preview.key == key {
                continue;
            }
            if let Some(old) = preview.image.take() {
                let _ = window.drop_image(old);
            }
            preview.key.clone_from(&key);
            let Some((path, _, _)) = &key else { continue };
            let request = source.read_blob(&id, path);
            cx.spawn(async move |this, cx| {
                let Ok(bytes) = request.await else { return };
                let image = cx
                    .background_executor()
                    .spawn(async move { surface.project(&bytes, dark) })
                    .await;
                let _ = this.update(cx, |view, cx| {
                    let slot = &mut view.previews[index];
                    if slot.key == key {
                        slot.image = image;
                        cx.notify();
                    }
                });
            })
            .detach();
        }
    }

    pub(super) fn pictures(&self, layout: &RoomLayout) -> gpui_kit::Div {
        let mut layer = div().absolute().size_full();
        for (preview, (x, y)) in self.previews.iter().zip([(82., 267.), (888., 545.)]) {
            if let Some(image) = &preview.image {
                layer = layer.child(
                    img(image.clone())
                        .absolute()
                        .left(px(layout.left + (x - 40.) * layout.scale))
                        .top(px((y - 40.) * layout.scale - layout.crop))
                        .size(px(80. * layout.scale)),
                );
            }
        }
        layer
    }
}

impl Surface {
    fn project(self, bytes: &[u8], dark: bool) -> Option<Arc<RenderImage>> {
        let mut reader = ImageReader::with_format(Cursor::new(bytes), ImageFormat::Png);
        let mut limits = Limits::default();
        limits.max_image_width = Some(8192);
        limits.max_image_height = Some(8192);
        limits.max_alloc = Some(128 * 1024 * 1024);
        reader.limits(limits);
        let source = reader.decode().ok()?;
        let (width, height, paper) = match self {
            Self::Canvas => (144, 140, [255, 235, 202, 255]),
            Self::Monitor => (136, 100, [35, 41, 73, 255]),
        };
        let mut face = RgbaImage::from_pixel(width, height, Rgba(paper));
        let thumb = source
            .resize(width - 6, height - 6, imageops::FilterType::Triangle)
            .into_rgba8();
        let left = i64::from((width - thumb.width()) / 2);
        let top = i64::from((height - thumb.height()) / 2);
        imageops::overlay(&mut face, &thumb, left, top);
        // Inverse of each face's projected X and Z axes at the 30 degree camera.
        let pixels = RgbaImage::from_fn(160, 160, |x, y| {
            let x = 2 * i64::from(x) - 159;
            let y = 2 * i64::from(y) - 159;
            let (u, v) = match self {
                Self::Canvas => (1027 * x - 43 * y, 136 * x + 1066 * y),
                Self::Monitor => (1009 * x, 1155 * y - 76 * x),
            };
            let u = u32::try_from(u.div_euclid(2000) + i64::from(width / 2)).unwrap_or(width);
            let v = u32::try_from(v.div_euclid(2000) + i64::from(height / 2)).unwrap_or(height);
            let Some(pixel) = face.get_pixel_checked(u, v) else {
                return Rgba([0; 4]);
            };
            let [mut red, mut green, mut blue, _] = pixel.0;
            if dark && matches!(self, Self::Canvas) {
                red /= 2;
                green /= 2;
                blue = blue / 2 + blue / 8;
            }
            Rgba([blue, green, red, 255])
        });
        Some(Arc::new(RenderImage::new(vec![image::Frame::new(pixels)])))
    }
}
