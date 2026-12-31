pub mod interact;
pub mod properties;
pub mod webview_host;
pub mod webview_wndproc;

pub use interact::BrowserInteractDialog;
pub use properties::{BrowserPropertiesAction, BrowserPropertiesDialog};

pub const TITLEBAR_H: i32 = 56;

/// Computes aspect-preserving Interact window dimensions matching `render_w x render_h`
/// 1:1 whenever it fits the monitor work area so responsive players (e.g. YouTube) never
/// experience a transient viewport resize or zoom flash when opening Interact.
pub fn compute_interact_window_size(
    render_w: i32,
    render_h: i32,
    scr_w: i32,
    scr_h: i32,
) -> (i32, i32) {
    let rw = render_w.max(100) as f64;
    let rh = render_h.max(100) as f64;
    let max_content_w = (scr_w - 60).max(640) as f64;
    let max_content_h = (scr_h - 64 - TITLEBAR_H).max(360) as f64;
    let scale = (max_content_w / rw).min(max_content_h / rh).min(1.0);
    let content_w = ((rw * scale).round() as i32).max(240);
    let content_h = ((rh * scale).round() as i32).max(240);
    ((content_w + 2).max(620), content_h + TITLEBAR_H + 1)
}

pub fn build_css_js(css: &str) -> String {
    let encoded = serde_json::to_string(css).unwrap_or_else(|_| "\"\"".to_string());
    format!(
        "(function(){{let s=document.getElementById('__mycam_css');if(!s){{s=document.createElement('style');s.id='__mycam_css';(document.head||document.documentElement).appendChild(s);}}s.textContent={encoded};}})();"
    )
}

pub fn build_audio_js(device_desc: &str, muted: bool, volume: f32) -> String {
    let escaped = device_desc.replace('\\', "\\\\").replace('"', "\\\"");
    let v = volume.clamp(0.0, 1.0);
    AUDIO_ROUTER_SHIM_TEMPLATE
        .replace("__SINK_ID__", "")
        .replace("__TARGET_LABEL__", &escaped)
        .replace("__MUTED__", if muted { "true" } else { "false" })
        .replace("__VOLUME__", &format!("{v:.3}"))
}

pub unsafe fn apply_audio_state_to_webview(st: &webview_host::WebViewHostState) {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_8;
    use webview2_com::{ExecuteScriptCompletedHandler, pwstr_from_str};
    use windows_core::{Interface, PCWSTR};

    unsafe {
        if let Some(ref wv) = st.webview {
            if let Ok(wv8) = wv.cast::<ICoreWebView2_8>() {
                let _ = wv8.SetIsMuted(st.muted || st.volume <= 0.001);
            }
            let escaped = st
                .audio_device_name
                .replace('\\', "\\\\")
                .replace('"', "\\\"");
            let shim = build_audio_js(&st.audio_device_name, st.muted, st.volume);
            let call = format!(
                "if(typeof window.__mycamSetAudioTarget!=='function'){{{shim}}}window.__mycamSetAudioTarget&&window.__mycamSetAudioTarget(\"\",\"{escaped}\",{},{:.3});",
                if st.muted { "true" } else { "false" },
                st.volume
            );
            let js = pwstr_from_str(&call);
            let cb = ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(())));
            let _ = wv.ExecuteScript(PCWSTR(js.as_ptr()), &cb);
        }
    }
}

pub unsafe fn poll_webview_audio_meter(state_ptr: *mut webview_host::WebViewHostState) {
    use std::sync::atomic::Ordering;
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_8;
    use windows::Win32::System::Threading::GetCurrentProcessId;
    use windows_core::Interface;

    unsafe {
        let st = &*state_ptr;
        if st.muted || st.volume <= 0.001 {
            st.audio_level_bits.store(0, Ordering::Relaxed);
            return;
        }
        let Some(ref wv) = st.webview else {
            return;
        };
        let mut playing = windows_core::BOOL(0);
        let is_playing_audio = wv
            .cast::<ICoreWebView2_8>()
            .ok()
            .and_then(|wv8| wv8.IsDocumentPlayingAudio(&mut playing).ok())
            .is_some()
            && playing.as_bool();
        if !is_playing_audio {
            st.audio_level_bits.store(0, Ordering::Relaxed);
            return;
        }
        let peak = crate::core::media_item::wasapi_audio::cached_webview_tree_audio_peak(
            GetCurrentProcessId(),
        );
        st.audio_level_bits.store(peak.to_bits(), Ordering::Relaxed);
    }
}

pub const DEFAULT_CSS: &str = "\
::-webkit-scrollbar { width: 8px; height: 8px; }\n\
::-webkit-scrollbar-track { background: #0e0e0e; }\n\
::-webkit-scrollbar-thumb { background: #2a2a2a; border-radius: 4px; }\n\
::-webkit-scrollbar-thumb:hover { background: #3e3e3e; }\
";

pub const AUDIO_ROUTER_SHIM_TEMPLATE: &str = r#"(function(){
if(window.__mycamAudioRouterInstalled)return;window.__mycamAudioRouterInstalled=true;
let __targetSinkId="__SINK_ID__",__targetLabel="__TARGET_LABEL__",__muted=__MUTED__,__volume=__VOLUME__;
const __origPlay=HTMLMediaElement.prototype.play;
const __tracked=new Set();
const __audioCtxs=new Set();
if(typeof window.AudioContext==='function'){
  const _OrigAC=window.AudioContext;
  window.AudioContext=function(...args){
    const ctx=new _OrigAC(...args);
    __audioCtxs.add(ctx);
    __applyCtxSink(ctx);
    return ctx;
  };
  window.AudioContext.prototype=_OrigAC.prototype;
}
function __pickOutputDevice(devs,target){
  const outs=(devs||[]).filter(d=>d.kind==='audiooutput' && d.deviceId && d.label);
  if(!outs.length)return null;
  const want=(target||'').toLowerCase().trim();
  if(!want)return null;
  const base=want.split('(')[0].trim();
  const isAlias=l=>l.startsWith('default - ')||l.startsWith('communications - ');
  return outs.find(d=>d.label.toLowerCase()===want)
    || outs.find(d=>{const l=d.label.toLowerCase();return !isAlias(l)&&l.includes(want);})
    || outs.find(d=>{const l=d.label.toLowerCase();return !isAlias(l)&&base&&l.includes(base);})
    || outs.find(d=>d.label.toLowerCase().includes(want))
    || null;
}
async function __resolveSinkId(){
  if(__targetSinkId || !__targetLabel || !navigator.mediaDevices || !navigator.mediaDevices.enumerateDevices)return __targetSinkId;
  try{
    const devs=await navigator.mediaDevices.enumerateDevices();
    const match=__pickOutputDevice(devs,__targetLabel);
    if(match && match.deviceId){__targetSinkId=match.deviceId;}
  }catch(_){}
  return __targetSinkId;
}
async function __applyCtxSink(ctx){
  try{
    const sid=await __resolveSinkId();
    if(ctx && typeof ctx.setSinkId==='function' && sid){await ctx.setSinkId(sid);}
  }catch(_){}
}
async function __applySink(el){
  try{
    if(!el || !(el instanceof HTMLMediaElement))return;
    __tracked.add(el);
    el.muted=__muted;
    el.volume=__volume;
    const sid=await __resolveSinkId();
    if(typeof el.setSinkId==='function' && sid && el.sinkId!==sid){
      await el.setSinkId(sid);
    }
  }catch(_){}
}
HTMLMediaElement.prototype.play=function(){
  __applySink(this);
  return __origPlay.apply(this,arguments);
};
window.__mycamSetAudioTarget=async function(sinkId,label,muted,volume){
  const labelChanged=typeof label==='string' && label!==__targetLabel;
  __targetSinkId=sinkId||"";
  if(typeof label==='string'){__targetLabel=label;}
  if(labelChanged && !sinkId){__targetSinkId="";}
  __muted=!!muted;
  if(typeof volume==='number' && isFinite(volume)){__volume=Math.max(0,Math.min(1,volume));}
  document.querySelectorAll('audio,video').forEach(__applySink);
  __tracked.forEach(__applySink);
  __audioCtxs.forEach(__applyCtxSink);
};
document.addEventListener('play',e=>__applySink(e.target),true);
document.addEventListener('playing',e=>__applySink(e.target),true);
document.addEventListener('loadedmetadata',e=>__applySink(e.target),true);
try{
  new MutationObserver(muts=>{
    for(const m of muts){
      for(const n of m.addedNodes){
        if(n instanceof HTMLMediaElement){__applySink(n);}
        else if(n && n.querySelectorAll){n.querySelectorAll('audio,video').forEach(__applySink);}
      }
    }
  }).observe(document,{childList:true,subtree:true});
}catch(_){}
setInterval(()=>{
  document.querySelectorAll('audio,video').forEach(el=>{
    if(el.muted!==__muted || (typeof el.volume==='number' && Math.abs(el.volume-__volume)>0.01) || (__targetSinkId && el.sinkId!==__targetSinkId)){
      __applySink(el);
    }
  });
},900);
})();"#;
