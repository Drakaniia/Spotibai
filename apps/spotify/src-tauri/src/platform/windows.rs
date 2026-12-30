use crate::adblock::{parse_byte_range, AdblockState, NetworkDecision};
use crate::downloads::{parse_local_audio_id, DownloadService};
use crate::policy;
use tauri::WebviewWindow;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2, ICoreWebView2Settings3, ICoreWebView2_2, ICoreWebView2_22,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_EVENT_SOURCE,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_WEBSOCKET, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST,
    COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
};
use webview2_com::{
    take_pwstr, WebMessageReceivedEventHandler, WebResourceRequestedEventHandler,
};
use windows::core::{Interface, HSTRING, PWSTR};
use windows::Win32::UI::Shell::SHCreateMemStream;

fn map_resource_context(ctx: COREWEBVIEW2_WEB_RESOURCE_CONTEXT) -> &'static str {
    match ctx {
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT => "document",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET => "stylesheet",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE => "image",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA => "media",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT => "font",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT => "script",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST
        | COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH => "xmlhttprequest",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_EVENT_SOURCE => "eventsource",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_WEBSOCKET => "websocket",
        _ => "other",
    }
}

/// Applies WebView2 lockdown settings and wires native network interception
/// directly into Brave's adblock-rust engine.
pub fn configure(
    window: &WebviewWindow,
    adblock: AdblockState,
    downloads: DownloadService,
) -> tauri::Result<()> {
    let win_for_msg = window.clone();
    let downloads_for_req = downloads.clone();
    let downloads_for_msg = downloads;
    window.with_webview(move |webview| unsafe {
        let Ok(core_webview2) = webview.controller().CoreWebView2() else {
            eprintln!("failed to obtain CoreWebView2");
            return;
        };

        apply_lockdown_settings(&core_webview2);

        let Ok(core_webview2_2) = core_webview2.cast::<ICoreWebView2_2>() else {
            eprintln!("failed to cast ICoreWebView2_2");
            return;
        };
        let Ok(env) = core_webview2_2.Environment() else {
            eprintln!("failed to obtain ICoreWebView2Environment");
            return;
        };

        let star = HSTRING::from("*");
        // Include Service Workers and Shared Workers so Spotify's worker fetches cannot bypass adblocking.
        let filter_registered = core_webview2
            .cast::<ICoreWebView2_22>()
            .and_then(|wv22| {
                wv22.AddWebResourceRequestedFilterWithRequestSourceKinds(
                    &star,
                    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                    COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
                )
            })
            .or_else(|_| {
                core_webview2.AddWebResourceRequestedFilter(
                    &star,
                    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                )
            });

        if let Err(err) = filter_registered {
            eprintln!("failed to register WebResourceRequested filter: {err}");
            return;
        }

        let handler = WebResourceRequestedEventHandler::create(Box::new(move |sender, args| {
            let Some(args) = args else {
                return Ok(());
            };
            let Ok(request) = args.Request() else {
                return Ok(());
            };

            let mut uri_ptr = PWSTR::null();
            if request.Uri(&mut uri_ptr).is_err() {
                return Ok(());
            }
            let uri = take_pwstr(uri_ptr);

            // Fast-path skip for internal/blob/data URIs.
            if !uri.starts_with("https://") && !uri.starts_with("http://") {
                return Ok(());
            }

            // Serve verified local downloaded audio same-origin with Range seeking.
            if let Some(video_id) = parse_local_audio_id(&uri) {
                let mut range_header = None;
                if let Ok(req_headers) = request.Headers() {
                    let mut ptr = PWSTR::null();
                    if req_headers.GetHeader(&HSTRING::from("Range"), &mut ptr).is_ok() {
                        range_header = Some(take_pwstr(ptr));
                    }
                }
                if let Some(slice) = downloads_for_req.read_audio_range(&video_id, range_header.as_deref()) {
                    let (status, reason, range_line) = if slice.is_partial {
                        (
                            206,
                            "Partial Content",
                            format!("\r\nContent-Range: bytes {}-{}/{}", slice.start, slice.end, slice.total),
                        )
                    } else {
                        (200, "OK", String::new())
                    };
                    let headers = HSTRING::from(format!(
                        "Content-Type: {}\r\nContent-Length: {}{range_line}\r\nAccept-Ranges: bytes\r\nCache-Control: no-store",
                        slice.mime,
                        slice.bytes.len()
                    ));
                    if let Some(stream) = SHCreateMemStream(Some(&slice.bytes)) {
                        if let Ok(resp) = env.CreateWebResourceResponse(&stream, status, &HSTRING::from(reason), &headers) {
                            let _ = args.SetResponse(&resp);
                        }
                    }
                } else {
                    let headers = HSTRING::from("Content-Type: text/plain\r\nCache-Control: no-store");
                    if let Ok(resp) = env.CreateWebResourceResponse(None, 404, &HSTRING::from("Not Found"), &headers) {
                        let _ = args.SetResponse(&resp);
                    }
                }
                return Ok(());
            }

            let mut ctx = COREWEBVIEW2_WEB_RESOURCE_CONTEXT(0);
            let resource_type = if args.ResourceContext(&mut ctx).is_ok() {
                map_resource_context(ctx)
            } else {
                "other"
            };

            let mut method_ptr = PWSTR::null();
            let method = if request.Method(&mut method_ptr).is_ok() {
                take_pwstr(method_ptr)
            } else {
                "GET".to_string()
            };

            let source_url = sender
                .and_then(|wv| {
                    let mut src_ptr = PWSTR::null();
                    wv.Source(&mut src_ptr).ok()?;
                    let s = take_pwstr(src_ptr);
                    (!s.is_empty()).then_some(s)
                })
                .unwrap_or_else(|| policy::SPOTIFY_HOME_URL.to_string());

            match adblock.check_request(&uri, &source_url, resource_type, &method) {
                NetworkDecision::Allow => {}
                NetworkDecision::Block => {
                    let reason = HSTRING::from("Blocked");
                    let headers = HSTRING::from("Content-Type: text/plain\r\nCache-Control: no-store");
                    if let Ok(resp) = env.CreateWebResourceResponse(None, 403, &reason, &headers) {
                        let _ = args.SetResponse(&resp);
                    }
                }
                NetworkDecision::Redirect { mime, body } => {
                    let mut range_header = None;
                    let mut origin_header = None;
                    if let Ok(req_headers) = request.Headers() {
                        let mut ptr = PWSTR::null();
                        if req_headers.GetHeader(&HSTRING::from("Range"), &mut ptr).is_ok() {
                            range_header = Some(take_pwstr(ptr));
                        }
                        let mut origin_ptr = PWSTR::null();
                        if req_headers.GetHeader(&HSTRING::from("Origin"), &mut origin_ptr).is_ok() {
                            let val = take_pwstr(origin_ptr);
                            if !val.is_empty() {
                                origin_header = Some(val);
                            }
                        }
                    }

                    let cors = match origin_header.as_deref() {
                        Some(origin) => format!(
                            "Access-Control-Allow-Origin: {origin}\r\nAccess-Control-Allow-Credentials: true\r\nVary: Origin"
                        ),
                        None => "Access-Control-Allow-Origin: *".to_string(),
                    };

                    let (status, reason, slice, range_line) = match range_header
                        .as_deref()
                        .and_then(|h| parse_byte_range(h, body.len()))
                    {
                        Some((start, end)) => (
                            206,
                            "Partial Content",
                            &body[start..=end],
                            format!("\r\nContent-Range: bytes {start}-{end}/{}", body.len()),
                        ),
                        None => (200, "OK", body, String::new()),
                    };

                    let reason = HSTRING::from(reason);
                    let headers = HSTRING::from(format!(
                        "Content-Type: {mime}\r\nContent-Length: {}{range_line}\r\nAccept-Ranges: bytes\r\n{cors}\r\nCache-Control: no-store",
                        slice.len()
                    ));
                    if let Some(stream) = SHCreateMemStream(Some(slice)) {
                        if let Ok(resp) =
                            env.CreateWebResourceResponse(&stream, status, &reason, &headers)
                        {
                            let _ = args.SetResponse(&resp);
                        }
                    }
                }
            }

            Ok(())
        }));

        let mut token = 0i64;
        if let Err(err) = core_webview2.add_WebResourceRequested(&handler, &mut token) {
            eprintln!("failed to add WebResourceRequested handler: {err}");
        }

        // Narrow window-chrome bridge for the frameless title bar; keeps Tauri IPC locked down.
        let msg_handler = WebMessageReceivedEventHandler::create(Box::new(move |_sender, args| {
            let Some(args) = args else {
                return Ok(());
            };
            let mut src_ptr = PWSTR::null();
            if args.Source(&mut src_ptr).is_err() {
                return Ok(());
            }
            let src = take_pwstr(src_ptr);
            let Ok(url) = url::Url::parse(&src) else {
                return Ok(());
            };
            if !policy::is_allowed_top_level(&url) {
                return Ok(());
            }

            let mut msg_ptr = PWSTR::null();
            if args.TryGetWebMessageAsString(&mut msg_ptr).is_err() {
                return Ok(());
            }
            let msg = take_pwstr(msg_ptr);

            // Only open.spotify.com may invoke the download bridge.
            if let Some(payload) = msg.strip_prefix("spotibai:dl:") {
                if url.host_str().map(|h| h.eq_ignore_ascii_case("open.spotify.com")).unwrap_or(false) {
                    downloads_for_msg.handle_raw_message(payload);
                }
                return Ok(());
            }

            let win = win_for_msg.clone();
            match msg.as_str() {
                "spotibai:min" => {
                    let _ = win_for_msg.run_on_main_thread(move || {
                        let _ = win.minimize();
                    });
                }
                "spotibai:max" => {
                    let _ = win_for_msg.run_on_main_thread(move || {
                        let next = !win.is_maximized().unwrap_or(false);
                        let _ = if next { win.maximize() } else { win.unmaximize() };
                        crate::sync_maximized(&win, next);
                    });
                }
                "spotibai:close" => {
                    let _ = win_for_msg.run_on_main_thread(move || {
                        let _ = win.close();
                    });
                }
                "spotibai:drag" => {
                    let _ = win_for_msg.run_on_main_thread(move || {
                        let _ = win.start_dragging();
                    });
                }
                "spotibai:query-max" => {
                    let _ = win_for_msg.run_on_main_thread(move || {
                        crate::sync_maximized(&win, win.is_maximized().unwrap_or(false));
                    });
                }
                _ => {}
            }

            Ok(())
        }));

        let mut msg_token = 0i64;
        if let Err(err) = core_webview2.add_WebMessageReceived(&msg_handler, &mut msg_token) {
            eprintln!("failed to add WebMessageReceived handler: {err}");
        }
    })
}

unsafe fn apply_lockdown_settings(core_webview2: &ICoreWebView2) {
    let Ok(settings) = core_webview2.Settings() else {
        return;
    };
    let _ = settings.SetAreDefaultContextMenusEnabled(false);
    let _ = settings.SetAreDevToolsEnabled(false);
    let _ = settings.SetIsStatusBarEnabled(false);
    let _ = settings.SetIsZoomControlEnabled(false);

    if let Ok(settings3) = settings.cast::<ICoreWebView2Settings3>() {
        let _ = settings3.SetAreBrowserAcceleratorKeysEnabled(false);
    }
}
