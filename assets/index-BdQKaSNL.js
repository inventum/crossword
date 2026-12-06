(function(){let e=document.createElement(`link`).relList;if(e&&e.supports&&e.supports(`modulepreload`))return;for(let e of document.querySelectorAll(`link[rel="modulepreload"]`))n(e);new MutationObserver(e=>{for(let t of e)if(t.type===`childList`)for(let e of t.addedNodes)e.tagName===`LINK`&&e.rel===`modulepreload`&&n(e)}).observe(document,{childList:!0,subtree:!0});function t(e){let t={};return e.integrity&&(t.integrity=e.integrity),e.referrerPolicy&&(t.referrerPolicy=e.referrerPolicy),t.credentials=e.crossOrigin===`use-credentials`?`include`:e.crossOrigin===`anonymous`?`omit`:`same-origin`,t}function n(e){if(e.ep)return;e.ep=!0;let n=t(e);fetch(e.href,n)}})();function e(e,t=!1){return window.__TAURI_INTERNALS__.transformCallback(e,t)}async function t(e,t={},n){return window.__TAURI_INTERNALS__.invoke(e,t,n)}var n;(function(e){e.WINDOW_RESIZED=`tauri://resize`,e.WINDOW_MOVED=`tauri://move`,e.WINDOW_CLOSE_REQUESTED=`tauri://close-requested`,e.WINDOW_DESTROYED=`tauri://destroyed`,e.WINDOW_FOCUS=`tauri://focus`,e.WINDOW_BLUR=`tauri://blur`,e.WINDOW_SCALE_FACTOR_CHANGED=`tauri://scale-change`,e.WINDOW_THEME_CHANGED=`tauri://theme-changed`,e.WINDOW_CREATED=`tauri://window-created`,e.WINDOW_SUSPENDED=`tauri://suspended`,e.WINDOW_RESUMED=`tauri://resumed`,e.WEBVIEW_CREATED=`tauri://webview-created`,e.DRAG_ENTER=`tauri://drag-enter`,e.DRAG_OVER=`tauri://drag-over`,e.DRAG_DROP=`tauri://drag-drop`,e.DRAG_LEAVE=`tauri://drag-leave`})(n||={});async function r(e,n){window.__TAURI_EVENT_PLUGIN_INTERNALS__.unregisterListener(e,n),await t(`plugin:event|unlisten`,{event:e,eventId:n})}async function i(n,i,a){return t(`plugin:event|listen`,{event:n,target:typeof a?.target==`string`?{kind:`AnyLabel`,label:a.target}:a?.target??{kind:`Any`},handler:e(i)}).then(e=>async()=>r(n,e))}var a=`a[href],button:not([disabled]),input:not([disabled]):not([type="hidden"]),select:not([disabled]),textarea:not([disabled]),[tabindex]:not([tabindex="-1"])`,o={none:`unchecked`,wrong:`incorrect`,correct:`correct`,revealed:`revealed`},s=null,c=!1;function l(e,t,n){return e<=0?-1:t<0||t>=e?n?e-1:0:n?t===0?e-1:t-1:t===e-1?0:t+1}function u(e,t,n,r,i,a){if(n)return`Black square`;let s=[`Row ${e}, column ${t}`];a!==null&&s.push(`${a.number} ${a.direction}`);let c=r===null||r===``?null:r;return s.push(c===null?`empty`:`letter ${c}`),s.push(o[i]),s.join(`, `)}function d(e){return e.closest(`[hidden]`)===null&&!e.hasAttribute(`disabled`)}function f(e){return[...e.querySelectorAll(a)].filter(d)}function ee(e){let t=s;if(t===null||!t.isConnected||e.key!==`Tab`||e.altKey||e.ctrlKey||e.metaKey||e.isComposing)return;let n=f(t);if(e.preventDefault(),e.stopPropagation(),n.length===0){t.focus();return}let r=n.indexOf(document.activeElement);n[l(n.length,r,e.shiftKey)]?.focus()}function te(e){return s=e,c||(c=!0,window.addEventListener(`keydown`,ee,!0)),e.contains(document.activeElement)||(f(e)[0]??e).focus(),()=>{s===e&&(s=null)}}var p=null,m=null,h=0,ne=0,g=!1,re=`playing`,_=null,ie=!1;function ae(){return typeof window<`u`&&`__TAURI_INTERNALS__`in window}function oe(){return p!==null&&m!==null}function v(){return _===null&&(_=ce(ge(0),!0).catch(e=>{throw _=null,e})),_}async function se(e){if(oe()||await v(),e.type===`newPuzzle`){if(m===null)throw Error(`no puzzle is loaded`);return ce(_e(m),!1)}if(p===null)throw Error(`no puzzle is loaded`);let t;try{t=p.dispatch_action(JSON.stringify(e))}catch(e){throw Error(be(e))}let n=ue(JSON.parse(t));return b(n.elapsedMs),n}async function ce(e,t){let n=await le();fe();let r=await fetch(he(e)),i=r.ok?await r.text():``;if(!r.ok||!i.trimStart().startsWith(`{`))throw Error(`Could not load the puzzle for ${e}.`);let a=me(e),o=pe(a),s;try{s=n.load_daily(i,o??void 0)}catch(e){let r=be(e);if(o!==null&&t&&r.startsWith(`progress:`))localStorage.removeItem(a),s=n.load_daily(i);else throw Error(r)}de(),m=e;let c=ue(JSON.parse(s));return b(c.elapsedMs),c}async function le(){if(p!==null)return p;let e=new URL(`wasm/crossword_wasm.js`,document.baseURI).href,t=await Function(`href`,`return import(href)`)(e);return await t.default(),p=t,t}function ue(e){return re=e.phase,e.phase===`playing`?(g||=(h=e.elapsedMs,ne=Date.now(),!0),{...e,elapsedMs:y()}):(g?(h=y(),g=!1):h=e.elapsedMs,{...e,elapsedMs:h})}function y(){return g?h+Math.max(0,Date.now()-ne):h}function de(){h=0,ne=0,g=!1}function b(e){if(p===null||m===null)return;let t=re===`solved`?ye(new Date):void 0,n=p.save_progress(BigInt(Math.max(0,Math.trunc(e))),t);try{localStorage.setItem(me(m),n)}catch{}}function fe(){ie||typeof window>`u`||(ie=!0,window.addEventListener(`pagehide`,()=>{b(y())}))}function pe(e){try{return localStorage.getItem(e)}catch{return null}}function me(e){return`daily:${e}`}function he(e){return new URL(`daily/${e}.json`,document.baseURI).href}function ge(e){let t=new Date;return ve(new Date(Date.UTC(t.getUTCFullYear(),t.getUTCMonth(),t.getUTCDate()+e)))}function _e(e){let[t,n,r]=e.split(`-`).map(e=>Number(e));return ve(new Date(Date.UTC(t,n-1,r+1)))}function ve(e){return`${e.getUTCFullYear()}-${String(e.getUTCMonth()+1).padStart(2,`0`)}-${String(e.getUTCDate()).padStart(2,`0`)}`}function ye(e){return`${e.getUTCFullYear()}-${String(e.getUTCMonth()+1).padStart(2,`0`)}-${String(e.getUTCDate()).padStart(2,`0`)}T${String(e.getUTCHours()).padStart(2,`0`)}:${String(e.getUTCMinutes()).padStart(2,`0`)}:${String(e.getUTCSeconds()).padStart(2,`0`)}Z`}function be(e){return e instanceof Error?e.message:String(e)}var x=[],xe=Promise.resolve(),S=null,C=null,Se=!1;function w(){return typeof window<`u`&&`__TAURI_INTERNALS__`in window}function T(e){S=e;for(let t of x)t(e);e.phase===`installing`?Ce():we()}function E(e){let t=xe.then(e,e);return xe=t.then(()=>void 0,()=>void 0),t}function Ce(){C===null&&w()&&(C=setInterval(()=>{E(async()=>{T(await t(`get_state`))})},500))}function we(){C!==null&&(clearInterval(C),C=null)}function Te(e){T(e)}function D(e){return x.push(e),S!==null&&e(S),w()&&!Se&&(Se=!0,E(async()=>{T(await t(`get_state`))})),()=>{let t=x.indexOf(e);t>=0&&x.splice(t,1)}}function O(e){let n={state:null};return E(async()=>{if(!w()){if(!oe()){if(S!==null){n.state=S;return}await v()}let t=await se(e);T(t),n.state=t;return}let r=await t(`dispatch`,{action:e});T(r),n.state=r}).then(()=>{let e=n.state;if(e===null)throw Error(`dispatch produced no state`);return e})}var Ee=`about-styles`,De=`https://www.gutenberg.org/`,Oe=`
#about-root {
  position: fixed;
  inset: 0;
  z-index: 40;
  display: grid;
  place-items: center;
  padding: 16px;
  background: rgba(20, 20, 20, 0.45);
  color: #1a1a1a;
  font: 16px/1.4 Helvetica, Arial, sans-serif;
}
#about-root .about-dialog {
  box-sizing: border-box;
  width: min(36rem, 100%);
  max-height: min(36rem, calc(100vh - 32px));
  display: flex;
  flex-direction: column;
  gap: 12px;
  overflow: hidden;
  background: #fff;
  color: #1a1a1a;
  border-radius: 8px;
  padding: 16px 18px;
  box-shadow: 0 10px 28px rgba(0, 0, 0, 0.28);
}
#about-root h2 {
  margin: 0;
  font-size: 1.25rem;
  line-height: 1.3;
}
#about-root .about-body {
  overflow: auto;
  min-height: 0;
}
#about-root .about-credit,
#about-root .about-notice {
  margin: 0;
  color: #1a1a1a;
}
#about-root .about-notice {
  margin-top: 12px;
  white-space: pre-wrap;
  font: 14px/1.45 Helvetica, Arial, sans-serif;
}
#about-root a {
  color: #083a8a;
}
#about-root .about-close {
  align-self: flex-end;
  background: #fff;
  color: #1a1a1a;
  border: 1px solid #3a3a3a;
  border-radius: 4px;
  padding: 4px 12px;
  font: inherit;
}
#about-root .about-close:hover {
  background: #f3f3f3;
}
#about-root :focus-visible {
  outline: 3px solid #0b57d0;
  outline-offset: 2px;
}
`,ke=!1,Ae=!1,k=!1,je=null,A=null;function Me(){return typeof window<`u`&&`__TAURI_INTERNALS__`in window}function j(e,t,n=[]){let r=document.createElement(e);for(let[e,n]of Object.entries(t))r.setAttribute(e,n);for(let e of n)r.append(typeof e==`string`?document.createTextNode(e):e);return r}function Ne(){if(document.getElementById(Ee)!==null)return;let e=document.createElement(`style`);e.id=Ee,e.textContent=Oe,document.head.append(e)}function Pe(e){if(!k||e.isComposing||e.key===`Tab`)return;if(e.key===`Escape`&&!e.altKey&&!e.ctrlKey&&!e.metaKey&&!e.shiftKey){e.preventDefault(),e.stopPropagation(),M();return}let t=e.target;(e.key===`Enter`||e.key===` `)&&t instanceof Element&&t.closest(`a, button`)!==null||(e.preventDefault(),e.stopPropagation())}function Fe(e){e.target===e.currentTarget&&M()}function Ie(){ke||(ke=!0,D(e=>{je=e,k&&Be()}),window.addEventListener(`keydown`,Pe,!0))}function Le(){!Ae&&Me()&&(Ae=!0,i(`menu-about`,()=>{He()}))}function Re(){let e=document.getElementById(`about-root`);if(e!==null)return e;let t=document.createElement(`div`);return t.id=`about-root`,t.addEventListener(`mousedown`,Fe),document.body.append(t),t}function ze(){let e=j(`div`,{class:`about-body`},[j(`p`,{class:`about-credit`},[`Webster's Unabridged Dictionary (1913) via OPTED and `,j(`a`,{href:De,rel:`noreferrer`,target:`_blank`},[`Project Gutenberg`]),`.`]),j(`div`,{class:`about-notices`})]),t=j(`button`,{type:`button`,class:`about-close`},[`Close`]);return t.addEventListener(`click`,()=>{M()}),j(`div`,{class:`about-dialog`,role:`dialog`,"aria-modal":`true`,"aria-labelledby":`about-title`,tabindex:`-1`},[j(`h2`,{id:`about-title`},[`Crossword`]),e,t])}function Be(){let e=document.querySelector(`#about-root .about-notices`);if(e===null)return;let t=(je?.notices??[]).map(e=>j(`p`,{class:`about-notice`,"data-notice":e.name},[e.text]));e.replaceChildren(...t)}function Ve(){Ie(),Le()}function He(){Ie(),Ne(),k=!0;let e=Re();if(e.querySelector(`[role="dialog"]`)===null){e.replaceChildren(ze());let t=e.querySelector(`[role="dialog"]`);t!==null&&(A?.(),A=te(t))}Be()}function M(){k=!1;let e=A;A=null,e?.(),document.getElementById(`about-root`)?.remove()}var Ue=new Set([`typeLetter`,`backspace`,`delete`,`navigate`]);function We(e){return/^[a-zA-Z]$/.test(e)}function Ge(e){return We(e.key)?e.key.toLowerCase():e.code!==void 0&&/^Key[A-Z]$/.test(e.code)?e.code.slice(3).toLowerCase():``}function Ke(e){return e.key===`Escape`&&!e.ctrlKey&&!e.metaKey&&!e.altKey&&!e.isComposing}function qe(e,t){let n=Ze(e,t);return n===null||e.repeat&&!Ue.has(n.type)?null:n}function Je(e,t){return t.confirmOpen&&Ke(e)&&!e.repeat}function Ye(e,t){return e.isComposing||t.confirmOpen||t.focus!==`list`||!t.thesaurusOpen||e.ctrlKey||e.metaKey||e.altKey||e.shiftKey?null:e.key===`ArrowUp`?-1:e.key===`ArrowDown`?1:null}function Xe(e){return e.confirmOpen||!e.thesaurusOpen?null:{type:`thesaurusClose`}}function Ze(e,t){if(e.isComposing||t.confirmOpen)return null;if(e.key===`Escape`)return e.ctrlKey||e.metaKey||e.altKey?null:Xe(t);if(e.metaKey||e.ctrlKey)return Qe(e);if(e.altKey)return null;switch(t.focus){case`grid`:return $e(e);case`list`:return et(e,t);case`search`:return null}}function Qe(e){if(!e.metaKey||e.ctrlKey)return null;let t=Ge(e);return t===`l`&&e.shiftKey&&!e.altKey?{type:`checkWord`}:t===`l`&&e.altKey&&!e.shiftKey?{type:`checkPuzzle`}:t===`l`&&!e.shiftKey&&!e.altKey?{type:`checkLetter`}:t===`e`&&e.shiftKey&&!e.altKey?{type:`revealWord`}:t===`e`&&!e.shiftKey&&!e.altKey?{type:`revealLetter`}:t===`n`&&!e.shiftKey&&!e.altKey?{type:`newPuzzle`}:null}function $e(e){if(We(e.key))return{type:`typeLetter`,letter:e.key.toLowerCase()};switch(e.key){case`ArrowLeft`:return{type:`navigate`,dir:`left`};case`ArrowRight`:return{type:`navigate`,dir:`right`};case`ArrowUp`:return{type:`navigate`,dir:`up`};case`ArrowDown`:return{type:`navigate`,dir:`down`};case`Tab`:return e.shiftKey?{type:`prevEntry`}:{type:`nextEntry`};case` `:return e.shiftKey?null:{type:`toggleDirection`};case`Backspace`:return{type:`backspace`};case`Delete`:return{type:`delete`};case`Enter`:case`NumpadEnter`:return{type:`thesaurusOpen`};default:return null}}function et(e,t){if(e.key!==`Enter`&&e.key!==`NumpadEnter`||!t.thesaurusOpen)return null;let n=t.highlightedWord;return n===null||n===``?null:{type:`thesaurusPick`,word:n}}var tt=`th-styles`,nt=`
.th-root {
  display: flex;
  flex-direction: column;
  min-height: 0;
  height: 100%;
}
.th-panel {
  box-sizing: border-box;
  display: flex;
  flex-direction: column;
  gap: 6px;
  min-height: 0;
  height: 100%;
  flex: 1 1 auto;
  overflow: hidden;
  padding: 8px 12px;
  background: #fafaf8;
  color: #1a1a1a;
  font: 13px/1.35 "Helvetica Neue", Helvetica, Arial, sans-serif;
}
.th-entry {
  margin: 0;
  font-size: 1rem;
  line-height: 1.2;
  font-weight: 700;
}
.th-search-label {
  display: block;
  font-size: 12px;
  color: #333;
}
.th-search {
  display: block;
  box-sizing: border-box;
  width: 100%;
  margin-top: 2px;
  padding: 6px 8px;
  border: 1px solid #222;
  border-radius: 4px;
  background: #fff;
  color: #1a1a1a;
  font: inherit;
}
.th-pattern {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: 0.35rem;
  margin: 0;
  color: #333;
}
.th-pattern-value {
  font-family: ui-monospace, Menlo, monospace;
  letter-spacing: 0.12em;
  background: #fff;
  border: 1px solid #b9b9b9;
  padding: 0 4px;
}
.th-pattern-value:empty,
.th-pattern-value[hidden] {
  display: none;
}
.th-chips {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}
.th-chip {
  font: inherit;
  color: inherit;
  background: #fff;
  border: 1px solid #b0b0b0;
  border-radius: 4px;
  padding: 3px 8px;
  cursor: pointer;
}
.th-chip[aria-pressed="true"] {
  background: #e7eef6;
  border-color: #1a1a1a;
  font-weight: 700;
}
.th-status {
  margin: 0;
  min-height: 0;
}
.th-status:empty { display: none; }
.th-results {
  flex: 1 1 auto;
  min-height: 0;
  overflow: auto;
  display: flex;
  flex-direction: column;
  gap: 3px;
}
.th-results[hidden] { display: none; }
.th-list {
  display: flex;
  flex-direction: column;
  gap: 3px;
}
.th-result {
  font: inherit;
  color: inherit;
  text-align: left;
  display: flex;
  justify-content: space-between;
  gap: 8px;
  width: 100%;
  padding: 3px 8px;
  border: 1px solid transparent;
  border-radius: 4px;
  background: transparent;
  cursor: pointer;
}
.th-result[aria-selected="true"] {
  background: #d7e6f5;
  font-weight: 700;
}
.th-meta {
  font-style: normal;
  color: #333;
  font-size: 12px;
  font-weight: 400;
}
.th-truncated {
  margin: 0;
  color: #333;
  font-size: 12px;
}
.th-truncated:empty { display: none; }
.th-search:focus-visible,
.th-chip:focus-visible,
.th-result:focus-visible {
  outline: 2px solid #1a1a1a;
  outline-offset: 1px;
}
`;function rt(){if(document.getElementById(tt))return;let e=document.createElement(`style`);e.id=tt,e.textContent=nt,document.head.append(e)}var it=80,N=null,at=!1,P=null,F=null,I=null,L=ot(),R=[],z=0,B=!1,V=null,H=!1;function ot(){return{length:!0,pattern:!0,excludeFilled:!0}}function st(){rt(),at||=(document.addEventListener(`focusin`,ut),!0),N?.(),N=null,ct(),N=D(lt)}function ct(){P!==null&&(clearTimeout(P),P=null),F=null,I=null,L=ot(),R=[],z=0,B=!1,V=null,H=!1}function lt(e){I=e;let t=document.getElementById(`thesaurus-root`);t&&dt(t,e)}function ut(e){let t=e.target;if(!(t instanceof Node))return;let n=document.getElementById(`thesaurus-root`);if(!n||!n.contains(t)){if(t===document.body||t===document.documentElement)return;V=null}else t instanceof Element&&(V=t.closest(`.th-results`)?`list`:t instanceof HTMLInputElement&&t.classList.contains(`th-search`)?`search`:null)}function dt(e,t){e.classList.add(`th-root`);let n=e.querySelector(`:scope > .th-panel`),r=!(n instanceof HTMLElement),i=n instanceof HTMLElement?n:vt();r&&e.replaceChildren(i);let a=i.querySelector(`.th-search`),o=i.querySelector(`.th-entry`),s=i.querySelector(`.th-pattern-summary`),c=i.querySelector(`.th-pattern-value`),l=i.querySelector(`.th-status`),u=i.querySelector(`.th-results`);if(!(a instanceof HTMLInputElement)||!(o instanceof HTMLElement)||!(s instanceof HTMLElement)||!(c instanceof HTMLElement)||!(l instanceof HTMLElement)||!(u instanceof HTMLElement))return;let d=t.thesaurus;o.textContent=d.entryLabel,s.textContent=ft(d),c.textContent=d.pattern,c.hidden=d.pattern===``,l.textContent=d.status??``,pt(i);let f=F===null&&a.value!==d.query&&d.query!==``;mt(a,d.query,r),ht(u,d);let ee=d.open&&!B,te=B&&!d.open;if(B=d.open,te){let t=document.activeElement;t instanceof HTMLElement&&e.contains(t)&&t.blur()}else _t(a,u,ee),d.open&&f&&a.focus({preventScroll:!0})}function ft(e){let t=[];return e.length!==null&&t.push(e.length===1?`1 letter`:`${e.length} letters`),e.pattern!==``&&t.push(`pattern`),t.join(` · `)}function pt(e){for(let t of[`length`,`pattern`,`excludeFilled`]){let n=e.querySelector(`[data-filter="${t}"]`);if(!(n instanceof HTMLButtonElement))continue;let r=L[t];n.setAttribute(`aria-pressed`,String(r)),n.classList.toggle(`th-on`,r)}}function mt(e,t,n){F===null?(n||document.activeElement!==e)&&(e.value=t):n&&(e.value=F)}function ht(e,t){let n=e.querySelector(`.th-list`),r=e.querySelector(`.th-truncated`);if(!(n instanceof HTMLElement)||!(r instanceof HTMLElement))return;if(!t.open||t.results===null){R=[],z=0,n.replaceChildren(),n.removeAttribute(`aria-activedescendant`),r.textContent=``,e.hidden=!0;return}e.hidden=!1;let i=R[z]?.word;R=t.results.candidates.slice();let a=i===void 0?-1:R.findIndex(e=>e.word===i);z=R.length===0?0:a>=0?a:0,n.replaceChildren(...R.map((e,t)=>gt(e,t))),U(e),r.textContent=R.length===0?`No matches`:t.results.truncated?`Showing ${R.length} of ${t.results.totalBeforeLimit}`:``}function gt(e,t){let n=document.createElement(`button`);n.type=`button`,n.className=`th-result`,n.id=`th-result-${t}`,n.role=`option`,n.dataset.word=e.word,n.dataset.index=String(t);let r=document.createElement(`span`);r.className=`th-word`,r.textContent=e.word;let i=document.createElement(`em`);i.className=`th-meta`;let a=e.senseLabel??``;return i.textContent=a===``?e.source:`${a} · ${e.source}`,n.append(r,i),n}function U(e){e.querySelectorAll(`.th-result`).forEach((e,t)=>{if(!(e instanceof HTMLButtonElement))return;let n=t===z;e.tabIndex=n?0:-1,e.setAttribute(`aria-selected`,n?`true`:`false`)});let t=e.querySelector(`.th-list`);t instanceof HTMLElement&&(R.length===0?t.removeAttribute(`aria-activedescendant`):t.setAttribute(`aria-activedescendant`,`th-result-${z}`))}function _t(e,t,n){if(n){e.focus();return}if(V===null)return;let r=document.getElementById(`thesaurus-root`),i=document.activeElement;if(!(r&&i instanceof Node&&r.contains(i))){if(V===`search`)e.focus();else if(V===`list`&&!t.hidden){let e=t.querySelector(`.th-result[aria-selected="true"]`);e instanceof HTMLElement&&e.focus()}}}function vt(){let e=document.createElement(`section`);e.className=`th-panel`,e.setAttribute(`aria-label`,`Thesaurus`);let t=document.createElement(`h2`);t.className=`th-entry`,t.id=`th-entry`;let n=document.createElement(`input`);n.className=`th-search`,n.id=`th-search`,n.type=`text`,n.maxLength=400,n.autocomplete=`off`,n.spellcheck=!1;let r=document.createElement(`label`);r.className=`th-search-label`,r.append(document.createTextNode(`Search the thesaurus`),n);let i=document.createElement(`p`);i.className=`th-pattern`,i.id=`th-pattern`;let a=document.createElement(`span`);a.className=`th-pattern-summary`;let o=document.createElement(`code`);o.className=`th-pattern-value`,i.append(a,o);let s=document.createElement(`div`);s.className=`th-chips`,s.setAttribute(`role`,`group`),s.setAttribute(`aria-label`,`Filters`),s.append(W(`length`,`Length`),W(`pattern`,`Pattern`),W(`excludeFilled`,`Hide used`));let c=document.createElement(`p`);c.className=`th-status`,c.setAttribute(`role`,`status`),c.setAttribute(`aria-live`,`polite`);let l=document.createElement(`div`);l.className=`th-results`,l.hidden=!0;let u=document.createElement(`div`);u.className=`th-list`,u.setAttribute(`role`,`listbox`),u.setAttribute(`aria-label`,`Thesaurus results`);let d=document.createElement(`p`);return d.className=`th-truncated`,l.append(u,d),e.append(t,r,i,s,c,l),n.addEventListener(`focus`,yt),n.addEventListener(`input`,bt),s.addEventListener(`click`,St),l.addEventListener(`keydown`,Ct),l.addEventListener(`click`,Tt),e}function W(e,t){let n=document.createElement(`button`);return n.type=`button`,n.className=`th-chip`,n.dataset.filter=e,n.textContent=t,n.setAttribute(`aria-pressed`,`true`),n}function yt(){I!==null&&!I.thesaurus.open&&O({type:`thesaurusOpen`})}function bt(e){let t=e.target;t instanceof HTMLInputElement&&(t.value.length>400&&(t.value=t.value.slice(0,400)),xt(t.value))}function xt(e){F=e,P!==null&&clearTimeout(P),P=setTimeout(()=>{P=null;let e=F;F=null,e!==null&&(I===null||e!==I.thesaurus.query)&&O({type:`thesaurusQuery`,query:e})},it)}function St(e){let t=e.target?.closest?.(`button.th-chip`);if(!(t instanceof HTMLButtonElement))return;let n=t.dataset.filter;(n===`length`||n===`pattern`||n===`excludeFilled`)&&(L[n]=!L[n],t.setAttribute(`aria-pressed`,String(L[n])),t.classList.toggle(`th-on`,L[n]),O({type:`thesaurusSetFilter`,name:n,value:L[n]}))}function Ct(e){if(I===null||!I.thesaurus.open)return;let t=e.currentTarget;if(!(t instanceof HTMLElement))return;let n={focus:`list`,thesaurusOpen:!0,confirmOpen:document.querySelector(`[role="dialog"]`)!==null,highlightedWord:R[z]?.word??null},r=Et(e),i=Ye(r,n);if(i!==null){e.preventDefault(),wt(t,i);return}let a=qe(r,n);a?.type===`thesaurusPick`&&(e.preventDefault(),H=!0,O(a),window.setTimeout(()=>{H=!1},0))}function wt(e,t){if(R.length===0)return;let n=z+t;if(n<0||n>=R.length)return;z=n,U(e);let r=e.querySelector(`.th-result[aria-selected="true"]`);r instanceof HTMLElement&&r.focus()}function Tt(e){if(H){H=!1;return}let t=e.currentTarget,n=e.target?.closest?.(`.th-result`);if(!(t instanceof HTMLElement)||!(n instanceof HTMLButtonElement))return;let r=n.dataset.word,i=Number(n.dataset.index);r!==void 0&&r!==``&&Number.isInteger(i)&&(z=i,U(t),O({type:`thesaurusPick`,word:r}))}function Et(e){return{key:e.key,code:e.code,ctrlKey:e.ctrlKey,metaKey:e.metaKey,shiftKey:e.shiftKey,altKey:e.altKey,isComposing:e.isComposing,repeat:e.repeat}}function Dt(e){let t=Math.floor((Number.isFinite(e)?Math.max(0,Math.floor(e)):0)/1e3);return`${Math.floor(t/60)}:${(t%60).toString().padStart(2,`0`)}`}function Ot(e,t,n,r){let i=Number.isFinite(e)?Math.max(0,e):0;return r?i+(Number.isFinite(n)&&Number.isFinite(t)?Math.max(0,n-t):0):i}var kt={none:null,wrong:`✗`,correct:`✓`,revealed:`◆`},At=!1,G=null,K=null,q=null,jt=0,Mt=0,J=null;function Nt(){return typeof window<`u`&&`__TAURI_INTERNALS__`in window}function Pt(){let e=document.getElementById(`app`);if(e)return e;let t=document.createElement(`div`);return t.id=`app`,document.body.append(t),t}function Y(e,t={},n=[]){let r=document.createElement(e);for(let[e,n]of Object.entries(t))e===`class`?r.className=n:r.setAttribute(e,n);for(let e of n)r.append(e);return r}async function X(e){try{await O(e)}catch{}}function Z(e,t,n){return t<0||n<0||t>=e.rows||n>=e.cols?null:e.cells[t*e.cols+n]??null}function Q(e){return e===null||e.block}function Ft(e){return e.cells.some(e=>e.letter!==null&&e.letter.length>0)}function It(e,t,n,r){if(Q(Z(e,t,n)))return null;let i=t,a=n;if(r===`across`)for(;a>0&&!Q(Z(e,i,a-1));)--a;else for(;i>0&&!Q(Z(e,i-1,a));)--i;return{row:i,col:a}}function Lt(e,t,n,r){let i=It(e,t,n,r);if(i===null)return null;let a=Z(e,i.row,i.col)?.number;return a==null?null:{number:a,direction:r}}function Rt(e){return Lt(e,e.cursor.row,e.cursor.col,e.direction)}function zt(e){let t=new Set,n=It(e,e.cursor.row,e.cursor.col,e.direction);if(n===null)return t;let r=n.row,i=n.col;for(;r<e.rows&&i<e.cols&&!Q(Z(e,r,i));)t.add(r*e.cols+i),e.direction===`across`?i+=1:r+=1;return t}function Bt(e,t,n,r){if(Q(Z(e,t,n)))return!1;if(r===`across`){let r=n===0||Q(Z(e,t,n-1)),i=n+1<e.cols&&!Q(Z(e,t,n+1));return r&&i}let i=t===0||Q(Z(e,t-1,n)),a=t+1<e.rows&&!Q(Z(e,t+1,n));return i&&a}function Vt(e,t){let n=null;for(let r=0;r<e.rows;r+=1)for(let i=0;i<e.cols;i+=1){let a=Z(e,r,i);if(a===null||a.block||a.number!==t.number)continue;let o={row:r,col:i};if(n===null&&(n=o),Bt(e,r,i,t.direction))return o}return n}function Ht(e,t,n,r){if(r.block)return u(t+1,n+1,!0,null,r.mark,null);let i=e.direction===`across`?`down`:`across`,a=Lt(e,t,n,e.direction)??Lt(e,t,n,i);return u(t+1,n+1,!1,r.letter,r.mark,a)}function Ut(e){let t=e.cells.filter(e=>e.mark===`wrong`).length,n=e.cells.filter(e=>e.mark===`revealed`).length;return e.phase===`solved`?n>0?`Solved. Revealed`:`Solved`:t>0&&n>0?`${t} incorrect. Revealed`:t>0?`${t} incorrect`:n>0?`Revealed`:``}function Wt(e){return e.puzzleId===``?`seed-${e.seed}`:e.puzzleId}function Gt(){return K===null?0:Ot(jt,Mt,Date.now(),K.phase===`playing`)}function Kt(e,t){let n=Dt(t);e.textContent=n,e.setAttribute(`aria-label`,`Elapsed ${n}`)}function qt(){if(K===null||K.phase!==`playing`||G===null)return;let e=G.querySelector(`.toolbar__time`);e!==null&&Kt(e,Gt())}function Jt(e,t,n){let r=Y(`button`,{type:`button`,"aria-label":t},[e]);return r.addEventListener(`click`,()=>{X({type:n})}),r}function Yt(e,t){let n=Y(`span`,{class:`toolbar__name`,id:`toolbar-${e}`},[e]),r=t.map(([e,t,n])=>Jt(e,t,n));return Y(`div`,{class:`toolbar__group`,role:`group`,"aria-labelledby":n.id},[n,...r])}function Xt(e){let t=Y(`span`,{class:`toolbar__time`});Kt(t,Gt());let n=Y(`p`,{class:`toolbar__status`,role:`status`,"aria-live":`polite`,"aria-atomic":`true`});n.textContent=Ut(e);let r=Y(`button`,{type:`button`,class:`toolbar__new`},[`New puzzle`]);return r.addEventListener(`click`,()=>un()),Y(`div`,{class:`toolbar`},[Y(`span`,{class:`toolbar__seed`},[Wt(e)]),Y(`span`,{class:`toolbar__size`},[`${e.rows}×${e.cols}`]),t,n,Y(`span`,{class:`toolbar__spacer`,"aria-hidden":`true`}),Yt(`Check`,[[`Letter`,`Check letter`,`checkLetter`],[`Word`,`Check word`,`checkWord`],[`Puzzle`,`Check puzzle`,`checkPuzzle`]]),Yt(`Reveal`,[[`Letter`,`Reveal letter`,`revealLetter`],[`Word`,`Reveal word`,`revealWord`]]),r])}function Zt(e,t,n,r){let i=Z(e,t,n)??{letter:null,mark:`none`,number:null,block:!0},a=!i.block&&e.cursor.row===t&&e.cursor.col===n,o=[`cell`];i.block&&o.push(`cell--block`),!i.block&&r.has(t*e.cols+n)&&o.push(`cell--entry`),a&&o.push(`cell--cursor`),!i.block&&i.mark!==`none`&&o.push(`cell--${i.mark}`);let s=Y(`div`,{class:o.join(` `),role:`gridcell`,"aria-label":Ht(e,t,n,i),"aria-rowindex":String(t+1),"aria-colindex":String(n+1),tabindex:a?`0`:`-1`});if(a&&s.setAttribute(`aria-selected`,`true`),!i.block&&i.number!==null&&s.append(Y(`span`,{class:`cell__num`,"aria-hidden":`true`},[String(i.number)])),!i.block){s.append(Y(`span`,{class:`cell__letter`},[i.letter??``]));let e=kt[i.mark];e!==null&&s.append(Y(`span`,{class:`cell__glyph`,"aria-hidden":`true`},[e])),s.addEventListener(`click`,()=>{X({type:`setCursor`,row:t,col:n})})}return s}function Qt(e){let t=Y(`div`,{class:`grid`,role:`grid`,"aria-label":`Puzzle`,"aria-rowcount":String(e.rows),"aria-colcount":String(e.cols)});t.style.setProperty(`--rows`,String(e.rows)),t.style.setProperty(`--cols`,String(e.cols)),t.style.aspectRatio=`${e.cols} / ${e.rows}`;let n=zt(e);for(let r=0;r<e.rows;r+=1){let i=Y(`div`,{class:`grid__row`,role:`row`});for(let t=0;t<e.cols;t+=1)i.append(Zt(e,r,t,n));t.append(i)}if(t.querySelector(`[tabindex="0"]`)===null){let e=t.querySelector(`[role="gridcell"]:not(.cell--block)`);e!==null&&(e.tabIndex=0)}return t}function $t(e,t){let n=`clues-${t}`,r=t===`across`?`clues clues--stack`:`clues clues--wrap`,i=t===`across`?`across`:`down`,a=Rt(e),o=e.clues.filter(e=>e.direction===t).map(e=>{let t=Y(`button`,{type:`button`,class:`clue`},[Y(`span`,{class:`clue__num`},[String(e.number)]),Y(`span`,{class:`clue__text`},[e.text])]);a!==null&&a.direction===e.direction&&a.number===e.number&&t.setAttribute(`aria-current`,`true`),t.addEventListener(`click`,()=>{mn(e)});let n=Y(`button`,{type:`button`,class:`clue__copy`,"aria-label":`Copy clue into thesaurus`},[`Copy`]);return n.addEventListener(`click`,()=>{hn(e)}),Y(`li`,{},[Y(`div`,{class:`clue-row`},[t,n])])});return Y(`section`,{class:i,"aria-labelledby":n},[Y(`h2`,{id:n,class:`clues__heading`},[t===`across`?`Across`:`Down`]),Y(`ol`,{class:r},o)])}function en(e,t){let n=t??Y(`div`,{id:`thesaurus-root`});n.id=`thesaurus-root`;let r=Y(`div`,{class:`side`},[n,$t(e,`across`)]);return Y(`div`,{class:`main`},[Y(`div`,{class:`grid-pane`},[Qt(e)]),r])}var tn=new Set([`LICENSE`,`LICENSE-DATA.md`]);function nn(e){let t=e.notices.filter(e=>!tn.has(e.name)).map(e=>Y(`p`,{class:`notice`,"data-notice":e.name},[e.text]));return t.length===0?null:Y(`div`,{class:`notices`},t)}function rn(e){let t=Y(`div`,{class:`install`}),n=e.notices.length>0?e.notices:[{name:`install`,text:``}];for(let e of n)t.append(Y(`p`,{class:`install__notice`,role:`status`,"aria-live":`polite`,"data-notice":e.name},[e.text]));return t}function an(e){let t=e===`newPuzzle`?{title:`New puzzle?`,body:`This puzzle has letters filled in. Start a new one?`,accept:`New puzzle`}:{title:`Reveal puzzle?`,body:`Reveal every letter? This counts as help.`,accept:`Reveal puzzle`},n=Y(`button`,{type:`button`,class:`confirm__cancel`},[`Cancel`]),r=Y(`button`,{type:`button`,class:`confirm__accept`},[t.accept]);return n.addEventListener(`click`,()=>dn()),r.addEventListener(`click`,()=>fn()),Y(`div`,{class:`confirm`,role:`dialog`,"aria-modal":`true`,"aria-labelledby":`confirm-title`,"aria-describedby":`confirm-body`,tabindex:`-1`},[Y(`h2`,{id:`confirm-title`},[t.title]),Y(`p`,{id:`confirm-body`},[t.body]),Y(`div`,{class:`confirm__actions`},[n,r])])}function on(e){if(q===null)return;let t=an(q),n=Y(`div`,{class:`confirm-backdrop`},[t]);n.addEventListener(`mousedown`,e=>{e.target===n&&dn()}),e.append(n),J=te(t)}function sn(e,t){e instanceof HTMLElement&&t!==null&&t.contains(e)&&e.isConnected?e.focus({preventScroll:!0}):G?.querySelector(`[role="gridcell"][tabindex="0"]`)?.focus({preventScroll:!0})}function cn(){let e=G?.querySelector(`.down .clues`);return{across:G?.querySelector(`.across`)?.scrollTop??0,downX:e?.scrollLeft??0,downY:e?.scrollTop??0}}function ln(e){let t=G?.querySelector(`.across`),n=G?.querySelector(`.down .clues`);t!=null&&(t.scrollTop=e.across),n!=null&&(n.scrollLeft=e.downX,n.scrollTop=e.downY);let r=G?.querySelector(`.clue[aria-current="true"]`);if(!(r instanceof HTMLElement))return;let i=r.closest(`.across, .down .clues`);if(!(i instanceof HTMLElement))return;let a=(r.closest(`li`)??r).getBoundingClientRect(),o=i.getBoundingClientRect();a.bottom>o.top&&a.top<o.bottom&&a.right>o.left&&a.left<o.right||r.scrollIntoView({block:`nearest`,inline:`nearest`})}function $(){let e=G,t=K;if(e===null||t===null)return;let n=document.activeElement,r=cn(),i=t.phase===`installing`?null:document.getElementById(`thesaurus-root`);if(i?.remove(),J?.(),J=null,t.phase===`installing`)e.replaceChildren(rn(t));else{let n=Y(`div`,{class:`play`},[Xt(t),en(t,i),$t(t,`down`)]),r=nn(t);r!==null&&n.append(r),e.replaceChildren(n)}e.dataset.phase=t.phase,q===null?(t.phase===`playing`||t.phase===`solved`)&&(ln(r),sn(n,document.getElementById(`thesaurus-root`)),ln(r)):on(e)}function un(){q===null&&(K!==null&&Ft(K)?(q=`newPuzzle`,$()):X({type:`newPuzzle`}))}function dn(){q!==null&&(q=null,$())}function fn(){if(q===null)return;let e=q;q=null,$(),X(e===`newPuzzle`?{type:`newPuzzle`}:{type:`revealPuzzle`})}function pn(){q===null&&(q=`revealPuzzle`,$())}function mn(e){if(K===null||K.phase===`installing`)return;let t=Vt(K,e);if(t===null)return;let n=K.direction!==e.direction;X({type:`setCursor`,row:t.row,col:t.col}),n&&X({type:`toggleDirection`})}function hn(e){mn(e);let t=e.text.trim().slice(0,400);t.length!==0&&X({type:`thesaurusQuery`,query:t})}function gn(){let e=document.activeElement;return!(e instanceof HTMLElement)||e===document.body?`grid`:document.getElementById(`thesaurus-root`)?.contains(e)?e.matches(`input, textarea, [contenteditable="true"]`)?`search`:`list`:e.closest(`[role="grid"]`)?`grid`:`search`}function _n(){let e=(document.getElementById(`thesaurus-root`)?.querySelector(`[aria-selected="true"]`))?.dataset.word?.trim()??``;return e===``?null:e}function vn(e){return{focus:gn(),thesaurusOpen:K?.thesaurus.open??!1,confirmOpen:e,highlightedWord:_n()}}function yn(e){return{key:e.key,code:e.code,ctrlKey:e.ctrlKey,metaKey:e.metaKey,shiftKey:e.shiftKey,altKey:e.altKey,isComposing:e.isComposing,repeat:e.repeat}}function bn(e){if(Je(yn(e),vn(!0))){e.preventDefault(),e.stopPropagation(),dn();return}if(e.key===`Tab`)return;let t=G?.querySelector(`[role="dialog"]`);e.target instanceof Node&&t?.contains(e.target)===!0||(e.preventDefault(),e.stopPropagation())}function xn(e){if(q!==null){bn(e);return}if(K===null||K.phase===`installing`)return;let t=qe(yn(e),vn(!1));t!==null&&(e.preventDefault(),t.type===`newPuzzle`?un():X(t))}function Sn(){Nt()&&i(`menu-reveal-puzzle`,()=>{pn()})}function Cn(){At||(At=!0,G=Pt(),window.addEventListener(`keydown`,xn),D(e=>{K=e,jt=e.elapsedMs,Mt=Date.now(),$()}),window.setInterval(qt,250),Sn())}Cn(),st(),Ve(),ae()||v().then(Te).catch(e=>{let t=document.getElementById(`app`),n=e instanceof Error?e.message:`Could not load the puzzle.`;t&&(t.textContent=n)});