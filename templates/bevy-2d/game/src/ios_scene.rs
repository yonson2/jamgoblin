//! The UIScene life cycle on iOS. iOS 27 starts an app built with its
//! SDK only when `Info.plist` declares scenes (`UIApplicationSceneManifest`). In a scene app
//! UIKit tells the scene, not the app delegate, when the app becomes active or goes to the
//! background, and it shows only windows that belong to a scene. winit 0.30 knows only the
//! app delegate: `forward_life_cycle` passes the scene's notifications to winit's delegate
//! (its `Resumed` makes Bevy create the window), and `join_scene` puts the window into the
//! scene. Drop this module when winit supports scenes (winit PR #4723).

use std::ptr::NonNull;

use bevy::{ecs::system::NonSendMarker, prelude::*, window::RawHandleWrapper};
use block2::RcBlock;
use objc2::{
    ClassType,
    runtime::{NSObjectProtocol, ProtocolObject},
};
use objc2_foundation::{MainThreadMarker, NSNotification, NSNotificationCenter};
use objc2_ui_kit::{
    UIApplication, UIApplicationDelegate, UISceneDidActivateNotification,
    UISceneDidEnterBackgroundNotification, UISceneWillDeactivateNotification,
    UISceneWillEnterForegroundNotification, UIView, UIWindowScene,
};
use raw_window_handle::RawWindowHandle;

pub(super) fn plugin(app: &mut App) {
    forward_life_cycle();
    app.add_systems(Update, join_scene);
}

type Delegate = ProtocolObject<dyn UIApplicationDelegate>;

fn forward_life_cycle() {
    let center = unsafe { NSNotificationCenter::defaultCenter() };
    let events: [(_, fn(&Delegate, &UIApplication)); 4] = unsafe {
        [
            (UISceneWillEnterForegroundNotification, |d, app| {
                d.applicationWillEnterForeground(app)
            }),
            (UISceneDidActivateNotification, |d, app| {
                d.applicationDidBecomeActive(app)
            }),
            (UISceneWillDeactivateNotification, |d, app| {
                d.applicationWillResignActive(app)
            }),
            (UISceneDidEnterBackgroundNotification, |d, app| {
                d.applicationDidEnterBackground(app)
            }),
        ]
    };
    for (name, forward) in events {
        let block = RcBlock::new(move |_: NonNull<NSNotification>| {
            let app = UIApplication::sharedApplication(MainThreadMarker::new().unwrap());
            if let Some(delegate) = unsafe { app.delegate() } {
                forward(&delegate, &app);
            }
        });
        // The observer lives as long as the app.
        std::mem::forget(unsafe {
            center.addObserverForName_object_queue_usingBlock(Some(name), None, None, &block)
        });
    }
}

/// Puts the window into the first window scene once both exist.
fn join_scene(_: NonSendMarker, windows: Query<&RawHandleWrapper>, mut joined: Local<bool>) {
    if *joined {
        return;
    }
    let Ok(handle) = windows.single() else {
        return;
    };
    let RawWindowHandle::UiKit(handle) = handle.get_window_handle() else {
        return;
    };
    let view: &UIView = unsafe { handle.ui_view.cast().as_ref() };
    let Some(window) = view.window() else {
        return;
    };
    let mtm = MainThreadMarker::new().unwrap();
    let scenes = unsafe { UIApplication::sharedApplication(mtm).connectedScenes() };
    let Some(scene) = scenes
        .iter()
        .find(|scene| scene.isKindOfClass(UIWindowScene::class()))
    else {
        return;
    };
    // SAFETY: the scene is a `UIWindowScene`.
    let scene = unsafe { &*(scene as *const _ as *const UIWindowScene) };
    unsafe { window.setWindowScene(Some(scene)) };
    window.makeKeyAndVisible();
    *joined = true;
}
