pub mod interact;
pub mod properties;
pub mod webview_host;
pub mod webview_wndproc;

pub use interact::BrowserInteractDialog;
pub use properties::{BrowserPropertiesAction, BrowserPropertiesDialog};

pub const DEFAULT_CSS: &str = "\
::-webkit-scrollbar { width: 8px; height: 8px; }\n\
::-webkit-scrollbar-track { background: #0e0e0e; }\n\
::-webkit-scrollbar-thumb { background: #2a2a2a; border-radius: 4px; }\n\
::-webkit-scrollbar-thumb:hover { background: #3e3e3e; }\
";

pub const AUDIO_ROUTER_SHIM_TEMPLATE: &str = r#"(function(){
if(window.__mycamAudioRouterInstalled)return;window.__mycamAudioRouterInstalled=true;
let __targetSinkId="__SINK_ID__",__targetLabel="__TARGET_LABEL__",__muted=__MUTED__;
const __origPlay=HTMLMediaElement.prototype.play;
const __tracked=new Set();
async function __applySink(el){
  try{
    __tracked.add(el);
    el.muted=__muted;
    if(typeof el.setSinkId==='function' && __targetSinkId){
      await el.setSinkId(__targetSinkId);
    }
  }catch(_){}
}
HTMLMediaElement.prototype.play=function(){
  __applySink(this);
  return __origPlay.apply(this,arguments);
};
window.__mycamSetAudioTarget=async function(sinkId,label,muted){
  __targetSinkId=sinkId||"";__targetLabel=label||"";__muted=!!muted;
  document.querySelectorAll('audio,video').forEach(__applySink);
  __tracked.forEach(__applySink);
};
})();"#;
