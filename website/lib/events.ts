import { CHECKOUT_URL } from './pro.ts'

export const EVENT_TARGETS = [
  'pro', 'setup', 'checkout-monthly', 'checkout-90-days', 'checkout-yearly', 'sample', 'pricing',
  'calculator', 'calculator-used', 'free-measure', 'review', 'demo-fix',
] as const
export type EventTarget = (typeof EVENT_TARGETS)[number]

export const CLICK_COUNTER = `(function(){
var n=navigator;if(n.globalPrivacyControl||n.doNotTrack==="1"||!n.sendBeacon)return;
var checkout=${JSON.stringify({ [CHECKOUT_URL.monthly]: 'checkout-monthly', [CHECKOUT_URL.days90]: 'checkout-90-days', [CHECKOUT_URL.yearly]: 'checkout-yearly' })};
var sections={"#sample-answer":"sample","#pricing":"pricing","#speed-budget":"calculator","#case-study":"review"};
var used=false,fixed=false;
function english(path){return path.replace(/^\\/zh(?=\\/)/,"")}
function send(to){
  var page=location.pathname;
  if(to&&/^\\/[a-z0-9/-]{0,100}$/.test(page))n.sendBeacon("/api/event",JSON.stringify({page:page,to:to}));
}
function count(e){
  if(e.type==="auxclick"&&e.button!==1)return;
  var el=e.target;if(!el||!el.closest)return;
  if(e.type==="click"&&!fixed&&el.closest("#shipping-replay button:enabled")){fixed=true;send("demo-fix");return}
  var a=el.closest("a[href]");if(!a)return;
  var to=checkout[a.href],here=english(location.pathname),there=english(a.pathname);
  if(a.origin===location.origin){
    if(there==="/pro")to=sections[a.hash]||(here!=="/pro"?"pro":"");
    if(there==="/pro/setup"&&here!==there)to="setup";
    if(there==="/docs/concepts/worth-it"&&here==="/pro")to="free-measure";
  }
  send(to);
}
document.addEventListener("change",function(e){
  if(!used&&e.target.closest&&e.target.closest("#speed-budget input:enabled")){used=true;send("calculator-used")}
});
document.addEventListener("click",count,true);document.addEventListener("auxclick",count,true);
})();`
