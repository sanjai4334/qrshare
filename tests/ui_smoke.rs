use std::cell::Cell;
use std::rc::Rc;

use i_slint_backend_testing::{TestingBackend, TestingBackendOptions};
use qrshare::qr::qr_image_for_text;
use qrshare::Overlay;
use slint::{
    ComponentHandle, LogicalPosition, PhysicalSize,
    platform::{Key, PointerEventButton, WindowEvent},
};

#[test]
fn overlay_renders_a_qr_code_without_panicking() {
    slint::platform::set_platform(Box::new(TestingBackend::new(TestingBackendOptions {
        mock_time: true,
        threading: false,
        renderer_name: Some("software".into()),
        ..Default::default()
    })))
    .expect("testing backend should initialize");

    let overlay = Overlay::new().expect("overlay should be created");
    let dismissed = Rc::new(Cell::new(false));
    let dismissed_flag = dismissed.clone();
    overlay.on_dismiss(move || dismissed_flag.set(true));

    overlay.set_qr_image(qr_image_for_text("QR Share smoke test").expect("QR should render"));
    overlay.set_has_qr(true);
    overlay.set_status_text("Scan with your phone".into());
    overlay
        .window()
        .set_size(PhysicalSize::new(1280, 800));
    overlay.show().expect("overlay should be shown");

    let snapshot = overlay
        .window()
        .take_snapshot()
        .expect("software renderer should produce a frame");

    assert_eq!(snapshot.width(), 1280);
    assert_eq!(snapshot.height(), 800);

    image::save_buffer(
        "target/qrshare-preview.png",
        snapshot.as_bytes(),
        snapshot.width(),
        snapshot.height(),
        image::ColorType::Rgba8,
    )
    .expect("preview should be written");

    let backdrop = snapshot.as_slice()[0];
    assert_eq!(backdrop.a, 255, "the backdrop should be opaque");
    assert!(
        backdrop.r > 0 || backdrop.g > 0 || backdrop.b > 0,
        "the backdrop should not be pure black"
    );

    let (mut min_x, mut max_x, mut min_y, mut max_y) = (usize::MAX, 0, usize::MAX, 0);
    for y in 150..650 {
        for x in 350..930 {
            let pixel = snapshot.as_slice()[y * snapshot.width() as usize + x];
            if pixel.r > 252 && pixel.g > 252 && pixel.b > 252 && pixel.a > 200 {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }
    let qr_center_x = (min_x + max_x) / 2;
    let qr_center_y = (min_y + max_y) / 2;
    assert!((qr_center_x as i32 - 640).abs() <= 2, "QR should be horizontally centered");
    assert!((qr_center_y as i32 - 400).abs() <= 2, "QR should be vertically centered");

    overlay.window().dispatch_event(WindowEvent::KeyPressed {
        text: Key::Escape.into(),
    });
    overlay.window().dispatch_event(WindowEvent::KeyReleased {
        text: Key::Escape.into(),
    });
    assert!(dismissed.get(), "Escape should dismiss the overlay");

    dismissed.set(false);
    click(&overlay, 640.0, 400.0);
    assert!(!dismissed.get(), "clicking the QR card should not dismiss the overlay");

    click(&overlay, 10.0, 10.0);
    assert!(dismissed.get(), "clicking the backdrop should dismiss the overlay");

    for (width, height, name) in [
        (800, 600, "target/qrshare-preview-800x600.png"),
        (640, 480, "target/qrshare-preview-640x480.png"),
    ] {
        overlay.window().set_size(PhysicalSize::new(width, height));
        let snapshot = overlay
            .window()
            .take_snapshot()
            .expect("resized overlay should render");
        assert_qr_is_centered(&snapshot);
        image::save_buffer(
            name,
            snapshot.as_bytes(),
            snapshot.width(),
            snapshot.height(),
            image::ColorType::Rgba8,
        )
        .expect("preview should be written");
    }

    overlay.set_has_qr(false);
    overlay.set_status_text("This clipboard content is too large for a QR code.".into());
    overlay.window().set_size(PhysicalSize::new(800, 600));
    let error_snapshot = overlay
        .window()
        .take_snapshot()
        .expect("error state should render");
    image::save_buffer(
        "target/qrshare-preview-error.png",
        error_snapshot.as_bytes(),
        error_snapshot.width(),
        error_snapshot.height(),
        image::ColorType::Rgba8,
    )
    .expect("error preview should be written");
}

fn assert_qr_is_centered(snapshot: &slint::SharedPixelBuffer<slint::Rgba8Pixel>) {
    let width = snapshot.width() as usize;
    let height = snapshot.height() as usize;
    let (mut min_x, mut max_x, mut min_y, mut max_y) = (usize::MAX, 0, usize::MAX, 0);

    for y in height / 5..height * 4 / 5 {
        for x in width / 5..width * 4 / 5 {
            let pixel = snapshot.as_slice()[y * width + x];
            if pixel.r > 252 && pixel.g > 252 && pixel.b > 252 && pixel.a > 200 {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }

    assert_ne!(min_x, usize::MAX, "the QR frame should be visible");
    let center_x = (min_x + max_x) / 2;
    let center_y = (min_y + max_y) / 2;
    assert!(
        (center_x as i32 - width as i32 / 2).abs() <= 2,
        "QR should stay horizontally centered at {width}x{height}"
    );
    assert!(
        (center_y as i32 - height as i32 / 2).abs() <= 2,
        "QR should stay vertically centered at {width}x{height}"
    );
}

fn click(overlay: &Overlay, x: f32, y: f32) {
    let position = LogicalPosition::new(x, y);
    overlay
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    overlay.window().dispatch_event(WindowEvent::PointerPressed {
        position,
        button: PointerEventButton::Left,
    });
    overlay.window().dispatch_event(WindowEvent::PointerReleased {
        position,
        button: PointerEventButton::Left,
    });
}
