"use strict";
// lucid: the interface. Rust sends what is true, this draws it and asks for things.
const icons={
 back:'M15.5 4.5 8 12l7.5 7.5',forward:'M8.5 4.5 16 12l-7.5 7.5',down:'M5 8.5l7 7 7-7',
 plus:'M4 12h16M12 4v16',close:'M5 5l14 14M19 5 5 19',minus:'M4 12h16',
 square:'<rect x="4.6" y="4.6" width="14.8" height="14.8" rx=".9"/>',
 search:'<circle cx="10.4" cy="10.4" r="7.5"/><path d="m16 16 5.2 5.2"/>',
 gear:'<path d="M9.8 2.5Q10 1.4 11 1.4h2q1 0 1.2 1.1l.5 1.8 1.7 1 2-.45q.9-.24 1.4.54l1.2 2q.5.88-.2 1.6l-1.35 1.4v2.95l1.45 1.5q.6.66.1 1.55l-1.2 2q-.5.78-1.4.54l-2-.5-1.7 1-.5 1.92q-.2 1.16-1.2 1.16h-2q-1 0-1.2-1.16l-.5-1.92-1.7-1-2 .5q-.9.24-1.4-.54l-1.2-2q-.5-.89.1-1.55l1.45-1.5V10.4L3.2 9q-.7-.72-.2-1.6l1.2-2q.5-.78 1.4-.54l2 .45 1.7-1z"/><circle cx="12" cy="12" r="3.7"/>',
 library:'<path d="M2.5 4h3.2v16H2.5zM9 4h3.2v16H9zM14.5 5l3.3-1 4.6 15-3.3 1z" stroke-width="1.4"/>',
 list:'M3.5 5.7h17M3.5 12h17M3.5 18.3h17',
 queue:'<path d="M3 5.5h11m3.5 0H21M3 12h18M3 18.5h10"/><path fill="currentColor" stroke="none" d="M16.7 15.2v6.6l5-3.3z"/>',
 clock:'<circle cx="12" cy="12" r="10"/><path d="M12 6v6l4 2"/>',
 more:'<g fill="currentColor" stroke="none"><circle cx="4.3" cy="12" r="1.88"/><circle cx="12" cy="12" r="1.88"/><circle cx="19.7" cy="12" r="1.88"/></g>',
 play:'<path fill="currentColor" stroke="none" d="M6 3.8c0-1 .9-1.45 1.8-.93l13 8.15a1.17 1.17 0 0 1 0 1.96l-13 8.15c-.9.52-1.8.07-1.8-.93z"/>',
 pause:'<path fill="currentColor" stroke="none" d="M5 4h5v16H5zm9 0h5v16h-5z"/>',
 prev:'<path fill="currentColor" stroke="none" d="M3.5 4.3h2.4v15.4H3.5zm16.7.92c0-1-.8-1.44-1.69-.87l-11 6.78a1.03 1.03 0 0 0 0 1.74l11 6.78c.89.57 1.69.13 1.69-.87z"/>',
 next:'<path fill="currentColor" stroke="none" d="M20.5 4.3h-2.4v15.4h2.4zM3.8 5.22c0-1 .8-1.44 1.69-.87l11 6.78a1.03 1.03 0 0 1 0 1.74l-11 6.78c-.89.57-1.69.13-1.69-.87z"/>',
 shuffle:'M2 6h2.7c2.3 0 3.1.7 4.9 3.2M2 18h2.7c5.7 0 7-12 12.8-12H22m-3.1-3L22 6l-3.1 3M14 15c1.65 2.35 2.6 3 4.6 3H22m-3.1-3 3.1 3-3.1 3',
 repeat:'M2.4 11.5A6.3 6.3 0 0 1 8.7 5.2H20m-3.2-3.1L20 5.2l-3.2 3.2M21.6 12.5a6.3 6.3 0 0 1-6.3 6.3H4m3.2 3.1L4 18.8l3.2-3.2',
 download:'<circle cx="12" cy="12" r="10.2"/><path d="M12 6.4v11m-4-4.1 4 4.1 4-4.1"/>',
 volume:'<path d="M2.4 8.6H6l5-4v14.8l-5-4H2.4zM15 8.2a5.25 5.25 0 0 1 0 7.6M18.1 4.6a9.2 9.2 0 0 1 0 14.8"/>',
 sound:'<path fill="currentColor" d="M2.4 8.6H6l5-4v14.8l-5-4H2.4z"/><path d="M15 8.2a5.25 5.25 0 0 1 0 7.6M18.1 4.6a9.2 9.2 0 0 1 0 14.8"/>',
 mute:'M2.4 8.6H6l5-4v14.8l-5-4H2.4zM16 9l6 6m0-6-6 6',
 expand:'M3 9V3h6m6 0h6v6m0 6v6h-6m-6 0H3v-6',
 info:'<path d="M4 2.7h16A2 2 0 0 1 22 4.7v12a2 2 0 0 1-2 2h-9l-5.6 3.2v-3.2H4a2 2 0 0 1-2-2v-12a2 2 0 0 1 2-2zM7 8.6h10M7 13.1h6"/>',
 heart:'<path d="M12 21 3.8 13A6 6 0 0 1 12 4.25 6 6 0 0 1 20.2 13z"/>',
 loved:'<path fill="currentColor" d="M12 21 3.8 13A6 6 0 0 1 12 4.25 6 6 0 0 1 20.2 13z"/>',
 copy:'<rect x="8.5" y="8.5" width="12" height="12.5" rx="2"/><path d="M15.5 8.5V5a2 2 0 0 0-2-2H5.5a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h3"/>',
 link:'M13.5 3.5h7v7M20.5 3.5 11 13M18 13.5V19a1.5 1.5 0 0 1-1.5 1.5H5A1.5 1.5 0 0 1 3.5 19V7.5A1.5 1.5 0 0 1 5 6h5.5',
 check:'M4 12l5 5L20 6',music:'<path d="M8 18V5l13-3v13M8 9l13-3"/><ellipse cx="5" cy="18" rx="3" ry="2.8"/><ellipse cx="18" cy="15" rx="3" ry="2.8"/>'
};
function addStars(){
 let seed=41;const rand=()=>((seed=Math.imul(seed,1664525)+1013904223>>>0)/4294967296);
 $$('.dust').forEach((layer,index)=>{
  let dots='';
  for(let i=0;i<(index?70:165);i++){
    const x=Math.round(rand()*800),y=Math.round(rand()*640),r=(.33+rand()*(index?1:.67)).toFixed(2);
    dots+='<circle opacity="'+(.24+rand()*.71).toFixed(2)+'" cx="'+x+'" cy="'+y+'" r="'+r+'"/>';
    if(i%7===0)dots+='<circle opacity=".09" cx="'+x+'" cy="'+y+'" r="'+r*2.3+'"/>';
  }
  const svg='<svg xmlns="http://www.w3.org/2000/svg" width="800" height="640" fill="'+(index?'#cfbaff':'#b4c9ff')+'">'+dots+'</svg>';
  layer.style.backgroundImage='url("data:image/svg+xml,'+encodeURIComponent(svg)+'")';
 });
}
const $=q=>document.querySelector(q), $$=q=>Array.from(document.querySelectorAll(q));
const app=$('.app'), search=$('#search'), filter=$('#filter'), menu=$('#menu'), modal=$('#modal'), tracks=$('#tracks');
const esc=t=>String(t??'').replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
const send=m=>window.ipc?.postMessage(JSON.stringify(m));
const command=(name,more)=>send({do:'engine',command:{command:name,...more}});
// Rust knows the addresses; the page only says which one.
const web=(what,uri='')=>send({do:'open',what,uri});
const icon=key=>{const d=icons[key];return '<svg viewBox="0 0 24 24" aria-hidden="true" stroke="currentColor" stroke-width="1.72" stroke-linecap="round" stroke-linejoin="round" fill="none">'+(d.startsWith('<')?d:'<path d="'+d+'"/>')+'</svg>';};
const setText=(el,t)=>{if(el.textContent!==t)el.textContent=t;};
const setHTML=(el,h)=>{if(el._html!==h)el.innerHTML=el._html=h;};
const setAttr=(el,k,v)=>{if(el.getAttribute(k)!==v)el.setAttribute(k,v);};
const label=(el,t)=>{setAttr(el,'title',t);setAttr(el,'aria-label',t);};
function setIcon(el,id,title){if(el.dataset.icon!==id){el.innerHTML=icon(id);el.dataset.icon=id;}if(title||el.title)label(el,title||el.title);}
$$('[data-i]').forEach(el=>setIcon(el,el.dataset.i));
const fmt=ms=>{const s=Math.floor(ms/1000);return Math.floor(s/60)+':'+String(s%60).padStart(2,'0');};
const many=(n,word)=>n+' '+word+(n===1?'':'s');
const cover=(url,extra='')=>url==='heart'?'<span class="cover likeArt">'+icon('loved')+'</span>':url?'<span class="cover '+extra+'"><img alt="" draggable="false" loading="lazy" decoding="async" src="'+esc(url)+'"></span>':'<span class="cover blank '+extra+'"></span>';
const pair=(name,sub)=>'<strong>'+esc(name)+'</strong><small>'+esc(sub)+'</small>';
const bars='<span class="bars"><i></i><i></i><i></i></span>';
const pref=(k,v)=>{if(v===undefined)return localStorage.getItem(k);localStorage.setItem(k,v);};

const liked={key:'liked',uri:'liked',kind:'Liked',name:'Liked Songs',sub:'Your saved songs',cover:'heart',art:'heart'};
let lib={playlists:[],albums:[],artists:[]}, me={name:'',image:''}, account='loading';
let tab='playlists', selection=liked, source=null, sort='Order', reverse=false, expanded=false, loved=false;
let priorVolume=+pref('volume')||50;
let player={logged_in:false,playing:false,track:{},position_ms:0,volume:priorVolume,shuffle:false,repeat:'off',queue:[]}, at=performance.now(), trouble='', starting=true;
// What Rust says about the two codes: the Client ID if there is one, and whether the engine still needs its key.
let codes={client:'',redirect:''}, noKey=false;
let back=[], ahead=[], shown=[], entries=[], upcoming=[], focused=true;
const cache=new Map();
const listOf=g=>cache.get(g.key)||{songs:[],done:false,error:''};

// Redrawing a button between press and release would swallow the click, so redraws wait for the release.
let pressed=false;const waiting=new Set();
const later=draw=>pressed&&!!waiting.add(draw);
function release(){
  pressed=false;
  setTimeout(()=>{
    if(!pressed&&waiting.size){const all=[...waiting];waiting.clear();all.forEach(draw=>draw());}
    endDrag();
  });
}
window.addEventListener('pointerdown',e=>{pressed=!!e.target.closest?.('button');volumeDrag=e.target.id==='volume';},true);
for(const t of ['pointerup','pointercancel'])window.addEventListener(t,release,true);
window.addEventListener('blur',release);

const tpl=document.createElement('template');
// Replaces only the parts that changed, so pictures do not reload and the keyboard keeps its place.
function patch(box,parts){
  const old=box._parts||[],active=document.activeElement,held=box.contains(active)?active.dataset:null;
  if(!box._parts)box.textContent='';
  for(let i=0;i<parts.length;i++){
    if(old[i]===parts[i])continue;
    tpl.innerHTML=parts[i];const n=tpl.content.firstChild;
    if(i<box.childNodes.length)box.replaceChild(n,box.childNodes[i]);else box.appendChild(n);
  }
  while(box.childNodes.length>parts.length)box.lastChild.remove();
  box._parts=parts;
  if(held&&!active.isConnected)for(const k of ['act','group','queue'])if(held[k]!=null)box.querySelector('[data-'+k+'="'+held[k]+'"]')?.focus({preventScroll:true});
}

function groups(){return tab==='playlists'?[liked,...lib.playlists]:lib[tab];}
// The list the music comes from. Once a song from somewhere else plays, no list claims it.
function playingFrom(){
  const s=player.track;if(!source||!s.uri)return source?.key||'';
  if(source.kind==='Artist')return s.artists.split(', ').includes(source.name)?source.key:'';
  const l=cache.get(source.key);
  if(!l?.done||l.error)return source.key;
  return l.songs.some(x=>x.uri===s.uri||(x.name===s.name&&x.artists===s.artists))?source.key:'';
}
function renderLibrary(){
  if(later(renderLibrary))return;
  entries=groups();
  const from=player.playing?playingFrom():'';
  let html=entries.map((g,i)=>'<button class="entry" data-group="'+i+'" title="'+esc(g.name)+'">'+cover(g.cover,g.kind==='Artist'?'artistArt':'')+'<span class="pair">'+pair(g.name,g.sub)+'</span>'+(from===g.key?'<span class="speaker">'+icon('sound')+'</span>':'')+'</button>');
  if(account==='none'){entries=[];html=['<div class="note">Show your playlists here.<br><button class="action" data-act="signin">Connect Spotify</button></div>'];}
  else{
    if(account==='old')html.unshift('<div class="note">Reconnect once for hearts, artists and picking any song.<br><button class="action" data-act="signin">Reconnect Spotify</button></div>');
    else if(!html.length)html=['<div class="note">'+(account==='loading'?'Loading…':'Nothing here yet.')+'</div>'];
  }
  const box=$('#libraryItems');patch(box,html);
  const buttons=box.querySelectorAll('[data-group]');entries.forEach((g,i)=>{const el=buttons[i],on=g.key===selection.key;el.classList.toggle('selected',on);if(on)setAttr(el,'aria-current','true');else el.removeAttribute('aria-current');});
  $$('[data-tab]').forEach(b=>setAttr(b,'aria-pressed',String(b.dataset.tab===tab)));
}
function fitTitle(){
  const h=$('#heading');h.style.fontSize='';
  if(!h.clientWidth)return;
  const old=parseFloat(getComputedStyle(h).fontSize);
  if(h.scrollWidth>h.clientWidth)h.style.fontSize=Math.max(21,old*h.clientWidth/h.scrollWidth*.985)+'px';
}
function renderHero(){
  const g=selection,l=listOf(g),h=$('#heading');
  setText($('#kind'),g.kind==='Liked'?'Playlist':g.kind);
  patch($('#art'),[cover(g.art||g.cover,g.kind==='Artist'?'artistArt':'')]);
  const by=g.kind==='Liked'?me.name:g.by||'';
  const face=by&&by===me.name&&me.image?'<img src="'+esc(me.image)+'" alt="">':'';
  const n=l.songs.length||(l.done?0:g.count)||0,min=Math.round(l.songs.reduce((s,t)=>s+t.duration_ms,0)/60000);
  const total=!n?(l.done?'No songs':''):many(n,'song')+(min&&l.done?', '+(min>=60?Math.floor(min/60)+' hr ':'')+min%60+' min':'');
  setHTML($('#meta'),(by?face+'<span class="by" title="'+esc(by)+'">'+esc(by)+'</span>'+(total?'<i></i>':''):'')+'<span>'+total+'</span>');
  if(h.textContent!==g.name){h.textContent=h.title=g.name;fitTitle();}
}
const wanted=()=>filter.value.trim().toLowerCase();
const inOrder=new Intl.Collator().compare;
function visible(){
  const q=wanted();
  const list=listOf(selection).songs.filter(s=>!q||[s.name,s.artists,s.album].some(x=>x.toLowerCase().includes(q)));
  if(sort!=='Order')list.sort((a,b)=>sort==='duration_ms'?a[sort]-b[sort]:inOrder(a[sort],b[sort]));
  return reverse?list.reverse():list;
}
function row(s,i){
  return '<button class="song trackGrid" data-index="'+i+'" data-uri="'+esc(s.uri)+'" title="'+esc(s.name+' · '+s.artists)+'"><span class="num"><span>'+(i+1)+'</span><span class="hoverPlay">'+icon('play')+'</span></span><span class="cell">'+cover(s.cover)+'<span class="pair">'+pair(s.name,s.artists)+'</span></span><span class="album">'+esc(s.album)+'</span><span class="end">'+fmt(s.duration_ms)+'</span></button>';
}
// Only the rows near the screen exist. The box around them keeps the height of the whole list.
// They are refilled in batches, SPARE rows each way once fewer than NEAR are left, so scrolling rarely repaints.
const SPARE=40,NEAR=20;let first=0,last=0,stale=true;
function place(redo){
  const space=tracks.firstElementChild;if(space?.className!=='space')return;
  stale=stale||redo===true;
  if(!space.firstElementChild)space.innerHTML=row(shown[0],0);
  // Not getBoundingClientRect: a row shrinks a little while it is pressed.
  const h=parseFloat(getComputedStyle(space.firstElementChild).height);if(!h)return;
  const n=shown.length,from=Math.floor(tracks.scrollTop/h),to=Math.ceil((tracks.scrollTop+tracks.clientHeight)/h);
  const enough=!stale&&first<=Math.max(0,from-NEAR)&&last>=Math.min(n,to+NEAR);
  const a=enough?first:Math.max(0,Math.min(n-1,from-SPARE)),b=enough?last:Math.min(n,to+SPARE);
  space.style.height=n*h+'px';space.style.paddingTop=a*h+'px';
  if(enough)return;
  const active=document.activeElement,at=space.contains(active)?active.dataset.index:null,have=new Map();
  for(const el of [...space.children]){
    const i=+el.dataset.index;
    if(i<a||i>=b||(stale&&el._html!==row(shown[i],i)))el.remove();else have.set(i,el);
  }
  let run=[];
  for(let i=a;i<=b;i++){
    const el=have.get(i);
    if(i<b&&!el){run.push(row(shown[i],i));continue;}
    if(!run.length)continue;
    tpl.innerHTML=run.join('');[...tpl.content.children].forEach((n,k)=>n._html=run[k]);
    space.insertBefore(tpl.content,el||null);run=[];
  }
  first=a;last=b;stale=false;markCurrent();
  if(at!==null&&!active.isConnected)space.querySelector('[data-index="'+at+'"]')?.focus({preventScroll:true});
}
function renderSongs(){
  if(later(renderSongs))return;
  shown=visible();
  const l=listOf(selection),old=tracks.querySelector('.note');
  // A finished list can carry a message too: it was longer than what can be shown.
  const note=l.error&&(shown.length||!l.done)?(l.done||!l.songs.length?'':'Some songs did not load. ')+l.error:
    shown.length?'':account==='none'?'Connect Spotify to see your songs.':l.done?'No songs found':'Loading…';
  if(!shown.length)tracks.querySelector('.space')?.remove();
  else if(!tracks.querySelector('.space'))tracks.insertAdjacentHTML('afterbegin','<div class="space"></div>');
  if(!note)old?.remove();
  else if(old)setText(old,note);
  else tracks.insertAdjacentHTML('beforeend','<div class="note">'+esc(note)+'</div>');
  place(true);
  $$('.tableHead [data-sort]').forEach(el=>el.classList.toggle('active',sort!=='Order'&&el.dataset.sort===sort));
  markCurrent();
}
function freshList(){tracks.scrollTop=0;renderSongs();}
function markCurrent(){
  const uri=player.track.uri;
  for(const el of $$('#tracks .song')){
    const on=!!uri&&el.dataset.uri===uri,state=on?(player.playing?'playing':'paused'):'';
    if((el.dataset.state||'')===state)continue;
    el.dataset.state=state;el.classList.toggle('current',on);
    if(on)el.setAttribute('aria-current','true');else el.removeAttribute('aria-current');
    const n=el.querySelector('.num');
    n.innerHTML=(on?(player.playing?bars:icon('play')):'<span>'+(+el.dataset.index+1)+'</span>')+'<span class="hoverPlay">'+icon(state==='playing'?'pause':'play')+'</span>';
  }
  const here=player.playing&&playingFrom()===selection.key;
  setIcon($('#playlistPlay'),here?'pause':'play',here?'Pause':'Play');
}
function setupNote(){
  if(trouble)return trouble;
  if(noKey)return 'Spotify’s engine needs your API key before it can play.';
  if(unpaired())return 'One-time setup: in Spotify on your phone or this PC, open Devices and pick lucid.';
  return '';
}
const unpaired=()=>!player.logged_in&&!starting&&!noKey;
function renderRight(){
  if(later(renderRight))return;
  const s=player.track,note=setupNote(),has=!!s.name;
  setText($('#rightTitle'),expanded?'Queue':'Now Playing');
  $('#queue').classList.toggle('allQueue',expanded);
  upcoming=player.queue.slice(0,expanded?30:3);
  patch($('#queue'),[...(expanded?[]:['<div id="largeArt">'+cover(s.cover)+'</div>']),
    '<div class="nowTitle"><div class="pair">'+pair(has?s.name:'Nothing playing',has?s.artists:'')+'</div>'+
    (has&&account==='ok'?'<button class="icon '+(loved?'on':'')+'" data-act="like" title="'+(loved?'Remove from':'Add to')+' Liked Songs" aria-pressed="'+loved+'">'+icon(loved?'loved':'heart')+'</button>':'')+'</div>',
    ...(note?['<div class="note">'+esc(note)+(noKey||unpaired()?'<br><button class="action" data-act="setup">Set up</button>':'')+'</div>']:['<button data-act="queue" class="upTitle"><span>'+icon('queue')+'</span>Up next</button>',
    ...(upcoming.length?upcoming.map((t,i)=>'<button class="queued" data-queue="'+i+'">'+cover(t.cover)+'<span class="pair">'+pair(t.name,t.artists)+'</span></button>'):['<div class="note">End of queue</div>'])])]);
}
const position=()=>Math.min(player.track.duration_ms||0,player.position_ms+(player.playing?performance.now()-at:0));
function updateProgress(){
  const total=player.track.duration_ms||0,range=$('#progress'),now=dragging?+range.value:position();
  range.max=total||1;if(!dragging)range.value=now;range.disabled=!total;
  range.style.setProperty('--percent',(total?100*now/total:0)+'%');
  setText($('#elapsed'),fmt(now));setText($('#duration'),fmt(total));
  setAttr(range,'aria-valuetext',fmt(now)+' of '+fmt(total));
}
function volumeUI(v){
  const r=$('#volume');r.value=v;r.style.setProperty('--percent',v+'%');
  setIcon($('#volumeIcon'),v?'volume':'mute',v?'Mute':'Unmute');
}
function renderNow(){
  const s=player.track;
  patch($('#smallArt'),[cover(s.cover)]);patch($('#smallInfo'),['<strong>'+esc(s.name||'lucid')+'</strong>','<small>'+esc(s.name?s.artists:'')+'</small>']);
  setIcon($('#play'),player.playing?'pause':'play',player.playing?'Pause':'Play');
  $$('[data-act=shuffle]').forEach(b=>{b.classList.toggle('on',player.shuffle);setAttr(b,'aria-pressed',String(player.shuffle));});
  const rep=$('.controls [data-act=repeat]'),mode=player.repeat||'off';
  rep.classList.toggle('on',mode!=='off');label(rep,{off:'Repeat off',context:'Repeat all',track:'Repeat one'}[mode]||'Repeat');
  setHTML(rep,icon('repeat')+(mode==='track'?'<b style="position:absolute;font-size:1.1rem">1</b>':''));
  volumeUI(player.volume);updateProgress();renderRight();
}
function render(){renderLibrary();renderHero();renderSongs();renderNow();}
function motion(){document.body.classList.toggle('still',pref('motion')==='off'||!focused||!player.playing||matchMedia('(prefers-reduced-motion: reduce)').matches);}

function closeDrawers(){app.classList.remove('showLeft','showRight');}
// Asks for a list's songs. What is already on screen stays until the new ones are here.
function load(g,again){
  const l=cache.get(g.key);
  if(!again&&l?.done&&!l.stale)return false;
  if(account==='loading'||account==='none')return false;
  send(g.kind==='Search'?{do:'search',key:g.key,q:g.name}:{do:'tracks',key:g.key,kind:g.kind,uri:g.uri});
  return true;
}
function navigate(g,remember=true){
  if(!g)return;
  clearTimeout(searchTimer);
  if(remember&&g.key!==selection.key){back.push(selection);ahead=[];}
  selection=g;sort='Order';reverse=false;filter.value='';$('.filter').classList.remove('open');filter.tabIndex=-1;
  if(g.kind!=='Search')search.value='';else if(search.value.trim()!==g.name)search.value=g.name;
  searchState();closeDrawers();load(g);renderLibrary();renderHero();freshList();
}
function setSource(){source={...selection,filter:wanted()};}
// Playing a song inside a list keeps the list going afterwards. The current song pauses instead, unless asked to start `again`.
function playSong(s,again){
  if(!s)return;
  if(!again&&s.uri===player.track.uri)return toggle();
  setSource();
  let i=shown.indexOf(s);if(i<0)i=shown.findIndex(x=>x.uri===s.uri);
  const natural=i>=0&&sort==='Order'&&!wanted()&&['Playlist','Album','Liked'].includes(selection.kind);
  send({do:'play',context:natural?selection.uri:null,track:s.uri,uris:i<0?[s.uri]:shown.slice(i,i+100).map(t=>t.uri)});
  renderLibrary();markCurrent();
}
function playAll(){
  const q=wanted();
  if(player.track.name&&playingFrom()===selection.key&&(player.playing||!q||source.filter===q))return toggle();
  if(q||sort!=='Order'||selection.kind==='Search'||selection.uri==='liked')return shown.length?playSong(shown[0],true):toast('No songs to play');
  setSource();
  send({do:'play',context:selection.uri,track:null,uris:shown.slice(0,100).map(t=>t.uri)});
  renderLibrary();markCurrent();
}
function toggle(){command(player.playing?'pause':'play');}
// The engine takes one song at a time, so a long list is cut and the message says so.
function queueAll(){
  const some=shown.slice(0,100);if(!some.length)return toast('No songs to add');
  some.forEach((s,i)=>setTimeout(()=>command('add_to_queue',{uri:s.uri}),i*40));
  toast(some.length<shown.length?'Adding the first '+some.length+' of '+shown.length+' songs to the queue':'Adding '+many(some.length,'song')+' to the queue');
}

// Liked Songs changes on screen at once; `likes` remembers where a song was in case Spotify refuses.
const likes=new Map();
function likeSong(s,on){
  if(!s?.uri)return;
  const known=[...cache.values()].flatMap(l=>l.songs).find(x=>x.uri===s.uri)||{album_uri:'',art:s.cover,...s};
  likes.set(s.uri,{song:known,index:Math.max(0,listOf(liked).songs.findIndex(x=>x.uri===s.uri))});
  send({do:'like',uri:s.uri,on});
  if(s.uri===player.track.uri){loved=on;renderRight();}
  keepLiked(known,on,0);
  toast(on?'Saved to Liked Songs':'Removed from Liked Songs');
}
function keepLiked(s,on,index){
  const l=cache.get('liked');
  if(!l?.done||l.songs.some(x=>x.uri===s.uri)===on)return;
  const songs=l.songs.filter(x=>x.uri!==s.uri);if(on)songs.splice(index,0,s);
  cache.set('liked',{...l,songs});
  if(selection.key==='liked'){renderHero();renderSongs();}
}

let toastTimer;
function toast(text,ms=3200){
  // An open dialog covers the rest of the page, so the message goes inside it.
  const el=$('#toast'),home=modal.open?modal:document.body;if(el.parentNode!==home)home.append(el);
  el.textContent=text;el.hidden=false;clearTimeout(toastTimer);toastTimer=setTimeout(()=>el.hidden=true,ms);
}
let menuFor=null,menuTop=0,byKeys=false,menuByKeys=false;
function closeMenu(returnFocus){
  if(menu.hidden)return;
  menu.hidden=true;const el=menuFor;menuFor=null;
  if(returnFocus&&menuByKeys&&el?.isConnected)el.focus({preventScroll:true});
}
function popup(el,items,point){
  if(!point&&menuFor===el)return closeMenu(true);
  menu.innerHTML=items.map((x,i)=>x?'<button data-option="'+i+'" class="'+(x[3]?'active':'')+'">'+icon(x[1])+'<span>'+esc(x[0])+'</span></button>':'<hr>').join('');
  menu.hidden=false;menu.scrollTop=0;menuFor=el;menuTop=tracks.scrollTop;menuByKeys=byKeys;
  const r=el.getBoundingClientRect(),{width,height}=menu.getBoundingClientRect();
  let x=point?.x??r.left,y=point?.y??(r.bottom+8);
  if(y+height>innerHeight-10)y=(point?.y??r.top)-height-7;
  menu.style.left=Math.max(9,Math.min(innerWidth-width-9,x))+'px';menu.style.top=Math.max(8,y)+'px';
  menu.onclick=e=>{const b=e.target.closest('[data-option]');if(!b)return;closeMenu(true);items[+b.dataset.option][2]();};
  if(byKeys)menu.querySelector('button').focus();
}
function dialog(title,content){
  document.body.append($('#toast'));
  modal.innerHTML='<div class="section-title"><h2>'+esc(title)+'</h2><button class="icon" title="Close" data-act="cancel">'+icon('close')+'</button></div>'+content;
  if(!modal.open)modal.showModal();
}
modal.addEventListener('close',()=>document.body.append($('#toast')));
function details(s){
  if(!s?.name)return toast('Nothing is playing');
  dialog('Track details','<div class="option"><b>'+esc(s.name)+'</b><span>'+fmt(s.duration_ms)+'</span></div><div class="option"><span>Artist</span><span>'+esc(s.artists)+'</span></div>'+(s.album?'<div class="option"><span>Album</span><span>'+esc(s.album)+'</span></div>':'')+(s.uri?.startsWith('spotify:track:')?'<button class="action quiet" data-act="openSong" data-uri="'+esc(s.uri)+'">Open in Spotify</button>':''));
}
function settings(){
  dialog('Settings','<label class="option">Animated starfield<input type="checkbox" id="motion" '+(pref('motion')!=='off'?'checked':'')+'></label><label class="option">Compact track list<input type="checkbox" id="compact" '+(app.classList.contains('compact')?'checked':'')+'></label><p>Ctrl K searches, Space plays or pauses, the arrow keys seek and Shift with an arrow skips.</p><div class="row">'+(account==='ok'||account==='old'?'<button class="action" data-act="reload">Refresh library</button><button class="action quiet" data-act="signin">Reconnect</button><button class="action quiet" data-act="disconnect">Disconnect</button>':'')+'<button class="action quiet" data-act="setup">Set up</button></div>');
  $('#motion').onchange=e=>{pref('motion',e.target.checked?'on':'off');motion();};
  $('#compact').onchange=()=>actions.compact();
}
// ---- Setting up: two codes only the user can get, and one tap in Spotify. ----
// A step that is done folds up; `redo` are the ones unfolded again to change something.
const redo=new Set();let asked=false,sending='';
const step=(id,n,title,body)=>'<section class="step" id="'+id+'"><h3><i>'+n+'</i>'+title+'</h3><p class="state"></p><div class="todo">'+body+'</div></section>';
const field=(id,type,name,button)=>'<form data-form="'+id+'"><input id="'+id+'" type="'+type+'" placeholder="'+name+'" aria-label="'+name+'" autocomplete="off" spellcheck="false"><button class="action">'+button+'</button></form>';
function setup(){
  asked=true;redo.clear();sending='';
  dialog('Set up lucid','<div id="setup"><p>You need Spotify Premium and two codes from Spotify’s developer site. They stay on this PC.</p>'+
    step('library',1,'Your library and search','<p>Make an app on Spotify’s dashboard. Any name will do. Tick Web API and give it this redirect address:</p><p class="address"><code>'+esc(codes.redirect)+'</code><button class="icon" data-act="copy" title="Copy">'+icon('copy')+'</button></p><button class="link" data-act="dashboard">Open the dashboard'+icon('link')+'</button>'+field('clientId','text','Client ID','Connect'))+
    step('sound',2,'Sound','<p>The sound comes from Spotify’s own engine, Soloist. lucid downloads it from Spotify as soon as it has your API key.</p><button class="link" data-act="soloist">Get an API key'+icon('link')+'</button>'+field('apiKey','password','API key','Save'))+
    step('device',3,'This PC as a speaker','<p>In Spotify on your phone or this PC, open Devices and pick <b>lucid</b>. Once is enough. If it isn’t there, check that both are on the same network and that the firewall lets Soloist through.</p>')+
    '<p class="small">Songs, covers and sound come from Spotify. lucid isn’t made by Spotify. Connecting means you accept its <button class="link" data-act="privacy">terms and privacy notes</button>.</p></div>');
  $('#clientId').value=codes.client||'';
  renderSetup();
  const first=$('.step:not(.done) input');if(first&&!first.value)first.focus({preventScroll:true});
}
function renderSetup(){
  if(!modal.open||!$('#setup'))return;
  $('.address code').textContent=codes.redirect;
  const connected=account==='ok'||account==='old',busy=!noKey&&!player.logged_in&&(starting||trouble);
  const state={
    library:[connected,connected?'Connected'+(me.name?' as '+me.name:'')+'.':sending==='library'?'Finish signing in in your browser. If it shows an error there, check the Client ID and the redirect address.':''],
    sound:[!noKey&&!busy,busy?trouble||'Starting the engine…':noKey?trouble:'The engine has its key.'],
    device:[player.logged_in,player.logged_in?'Paired.':'']
  };
  for(const [id,[done,text]] of Object.entries(state)){
    const el=$('#'+id),again=id==='library'?'Change the Client ID':id==='sound'?'Change the key':'';
    el.classList.toggle('done',done);el.classList.toggle('fold',(done||(id==='sound'&&!!busy))&&!redo.has(id));
    setHTML(el.querySelector('h3 i'),done?icon('check'):{library:'1',sound:'2',device:'3'}[id]);
    setHTML(el.querySelector('.state'),text?esc(text)+(again&&(done||trouble)&&el.classList.contains('fold')?' <button class="link" data-act="redo" data-step="'+id+'">'+again+'</button>':''):'');
  }
}
// Opens by itself once per start, and only if a code is missing. The engine can report that before Rust has sent the address to show.
function offerSetup(){if(!asked&&codes.redirect&&(noKey||codes.client===null)&&!modal.open)setup();else renderSetup();}
modal.addEventListener('submit',e=>{
  e.preventDefault();
  const input=e.target.querySelector('input'),value=input.value.trim(),key=e.target.dataset.form==='apiKey';
  if(!value)return input.focus();
  if(key){send({do:'key',key:value});input.value='';redo.delete('sound');}
  else{send({do:'client',id:value});redo.delete('library');sending='library';}
  renderSetup();
});
function copyAddress(){
  const el=$('.address code'),byHand=()=>{getSelection().selectAllChildren(el);toast('Press Ctrl C to copy');};
  if(navigator.clipboard)navigator.clipboard.writeText(el.textContent).then(()=>toast('Copied'),byHand);else byHand();
}

function setSort(key){reverse=key!=='Order'&&sort===key&&!reverse;sort=key;freshList();}
const panelOpen=()=>getComputedStyle($('#right')).display!=='none';
function showPanel(all){expanded=all;app.classList.remove('hideRight','showLeft');app.classList.add('showRight');renderRight();$('#queue').scrollTop=0;}
function setFocusMode(on){
  app.classList.toggle('focus',on);document.body.classList.toggle('focus',on);if(on){expanded=false;renderRight();}
  closeDrawers();label($('#expand'),on?'Back to library':'Focus mode');fitTitle();
}
// The account's answer reloads the list on screen, so only the library is asked for here.
function reload(){if(modal.open)modal.close();send({do:'library'});toast('Refreshing your library');}

const actions={
  home:()=>{tab='playlists';navigate(liked);},
  library:()=>{app.classList.toggle('showLeft');app.classList.remove('showRight');},
  dismiss:closeDrawers,
  back:()=>{if(back.length){ahead.push(selection);navigate(back.pop(),false);}},
  forward:()=>{if(ahead.length){back.push(selection);navigate(ahead.pop(),false);}},
  clear:()=>{search.value='';search.dispatchEvent(new Event('input'));search.focus();},
  reload,settings,cancel:()=>modal.close(),
  signin:()=>{if(!codes.client)return setup();if(modal.open)modal.close();send({do:'signin'});toast('Finish signing in in your browser');},
  disconnect:()=>{modal.close();send({do:'disconnect'});},
  setup,copy:copyAddress,redo:b=>{redo.add(b.dataset.step);renderSetup();$('#'+b.dataset.step+' input').focus();},
  dashboard:()=>web('dashboard'),soloist:()=>web('soloist'),privacy:()=>web('privacy'),openSong:b=>web('song',b.dataset.uri),
  minimise:()=>send({do:'window',act:'min'}),maximise:()=>send({do:'window',act:'max'}),close:()=>send({do:'window',act:'close'}),
  focus:()=>setFocusMode(!app.classList.contains('focus')),
  play:toggle,prev:()=>command('skip_prev'),next:()=>command('skip_next'),
  playlist:playAll,
  shuffle:()=>command('set_shuffle',{enabled:!player.shuffle}),
  repeat:()=>{const m=player.repeat;command('set_repeat_context',{enabled:m!=='context'&&m!=='track'});command('set_repeat_track',{enabled:m==='context'});},
  mute:()=>{if(player.volume){priorVolume=player.volume;setVolume(0);}else setVolume(priorVolume);},
  queue:()=>{
    if(app.classList.contains('focus'))setFocusMode(false);
    if(!expanded||!panelOpen())showPanel(true);else if(innerWidth<=1100)actions.hideRight();else showPanel(false);
  },
  showPlaying:()=>{if(app.classList.contains('focus'))setFocusMode(false);else showPanel(false);},
  hideRight:()=>{
    if(app.classList.contains('focus'))return setFocusMode(false);
    // In a narrow window the panel is only a drawer; closing it says nothing about the wide layout.
    app.classList.remove('showRight');if(innerWidth>1100)app.classList.add('hideRight');expanded=false;renderRight();
  },
  info:()=>details(player.track),
  like:()=>likeSong(player.track,!loved),
  more:el=>{const here=player.playing&&playingFrom()===selection.key;popup(el,[[here?'Pause':'Play',here?'pause':'play',playAll],['Add these to queue','queue',queueAll],['Refresh','repeat',()=>{if(load(selection,true))toast('Refreshing');}]]);},
  filter:()=>{const open=$('.filter').classList.toggle('open');filter.tabIndex=open?0:-1;if(open)filter.focus();else{filter.value='';renderSongs();}},
  compact:()=>{const on=app.classList.toggle('compact');pref('compact',on?'on':'off');$('#viewLabel').textContent=on?'Compact':'List';place();},
  view:el=>popup(el,[[app.classList.contains('compact')?'List view':'Compact view','list',actions.compact],null,...[['Order','Original order'],['name','Sort by title'],['album','Sort by album'],['duration_ms','Sort by time']].map(([k,t])=>[t,sort===k?'check':'list',()=>{sort=k;reverse=false;freshList();},sort===k])])
};
document.addEventListener('click',e=>{
  const b=e.target.closest('button,[data-act]');byKeys=e.detail===0;
  if(!e.target.closest('#menu')&&b?.dataset.act!=='more'&&b?.dataset.act!=='view')closeMenu();
  if(!b||b.disabled)return;
  const d=b.dataset;
  if(d.act)actions[d.act]?.(b);
  else if(d.tab){tab=d.tab;renderLibrary();$('#libraryItems').scrollTop=0;}
  else if(d.group!=null)navigate(entries[+d.group]);
  else if(d.queue!=null)skipTo(+d.queue);
  else if(d.sort)setSort(d.sort);
  else if(d.index!=null)playSong(shown[+d.index]);
  // After a mouse click the keys go back to the player; after Enter the focus stays put.
  if(!byKeys&&document.activeElement?.matches('button'))document.activeElement.blur();
});
// The queue may have moved on since it was drawn, so this looks for the song and not the place.
function skipTo(i){
  const uri=upcoming[i]?.uri,to=player.queue[i]?.uri===uri?i:player.queue.findIndex(t=>t.uri===uri);
  for(let n=0;n<=to;n++)command('skip_next');
}
tracks.addEventListener('contextmenu',e=>{
  const el=e.target.closest('.song');if(!el)return;const s=shown[+el.dataset.index];byKeys=e.button!==2;
  popup(el,[['Play','play',()=>playSong(s,true)],['Add to queue','queue',()=>{command('add_to_queue',{uri:s.uri});toast('Added to queue');}],
    ...(account==='ok'?[['Save to Liked Songs','heart',()=>likeSong(s,true)]]:[]),
    ...(s.album_uri?[['Open album','music',()=>navigate({key:s.album_uri,uri:s.album_uri,kind:'Album',name:s.album,by:s.artists,cover:s.cover,art:s.art})]]:[]),
    ['Open in Spotify','link',()=>web('song',s.uri)],
    ['Track details','info',()=>details(s)]],{x:e.clientX,y:e.clientY});
});
window.addEventListener('contextmenu',e=>{e.preventDefault();if(!e.target.closest('.song'))closeMenu();});
document.addEventListener('scroll',e=>{if(e.target!==menu&&(e.target!==tracks||Math.abs(tracks.scrollTop-menuTop)>2))closeMenu();},{capture:true,passive:true});
modal.addEventListener('click',e=>{if(e.target===modal){const r=modal.getBoundingClientRect();if(e.clientX<r.left||e.clientX>r.right||e.clientY<r.top||e.clientY>r.bottom)modal.close();}});

let searchTimer;
function searchState(){const typed=!!search.value;$$('.search kbd').forEach(k=>k.hidden=typed);$('.search button').hidden=!typed;}
search.addEventListener('input',()=>{
  searchState();clearTimeout(searchTimer);
  const q=search.value.trim();
  if(!q){if(selection.kind==='Search')navigate(back.pop()||liked,false);return;}
  searchTimer=setTimeout(()=>navigate({key:'search:'+q,uri:'',kind:'Search',name:q,cover:'',art:''},selection.kind!=='Search'),350);
});
filter.addEventListener('input',freshList);

// Sends the first value at once, then the newest one every `ms`.
function paced(run,ms){
  let timer=0,next=null;
  const go=v=>{run(v);timer=setTimeout(()=>{timer=0;if(next!==null){const n=next;next=null;go(n);}},ms);};
  const f=v=>{if(timer)next=v;else go(v);};f.drop=()=>next=null;return f;
}
// The engine keeps talking while a slider moves, and for a moment its old volume and position are out of date.
// They are kept aside for a second; `held` is the last such message, used if nothing newer follows.
const HOLD=1000;let volumeAt=-1e9,seekAt=-1e9,volumeDrag=false,held=null,settleTimer;
function settleSoon(){clearTimeout(settleTimer);settleTimer=setTimeout(settle,HOLD+50);}
function settle(){
  if(volumeDrag)return settleSoon();
  if(player.volume)priorVolume=player.volume;
  if(!held)return;
  const {m,since}=held;held=null;
  if(m.player.playing)m.player.position_ms+=performance.now()-since;
  window.lucid(m);
}
const sendVolume=paced(volume=>command('set_volume',{volume}),80);
function setVolume(v){player.volume=v;volumeAt=performance.now();volumeUI(v);sendVolume(v);settleSoon();}
$('#volume').oninput=e=>setVolume(+e.target.value);
// Unmuting returns to where a drag ended, never to a value it only passed on the way to 0.
$('#volume').onchange=()=>{if(volumeDrag&&player.volume)priorVolume=player.volume;};

const sendSeek=paced(ms=>command('seek',{position_ms:Math.round(ms)}),120);
function seek(ms){
  const total=player.track.duration_ms;if(!total)return;
  player.position_ms=Math.max(0,Math.min(total,ms));at=seekAt=performance.now();
  updateProgress();sendSeek(player.position_ms);settleSoon();
}
// `seekUri` is the song the drag began on; if another one starts meanwhile, letting go does nothing.
const progress=$('#progress');let dragging=0,seekUri='';
progress.oninput=()=>{seekUri=seekUri||player.track.uri;dragging=seekUri===player.track.uri?1:0;updateProgress();};
progress.onchange=()=>{const to=+progress.value,same=seekUri===player.track.uri;dragging=0;seekUri='';if(same)seek(to);else updateProgress();};
function endDrag(){
  volumeDrag=false;
  if(seekUri){dragging=0;seekUri='';updateProgress();}
  if(document.activeElement?.type==='range')document.activeElement.blur();
}

window.addEventListener('keydown',e=>{
  const key=e.key,ctrl=e.ctrlKey||e.metaKey,field=e.target.closest?.('input');
  // On a Russian layout the K key types another letter, so its place on the keyboard counts too.
  if(ctrl&&(key.toLowerCase()==='k'||(e.code==='KeyK'&&key>'\x7f'))){
    e.preventDefault();if(modal.open)modal.close();closeMenu();if(app.classList.contains('focus'))setFocusMode(false);search.focus();search.select();return;
  }
  if(modal.open)return;
  if(key==='Escape'){
    if(!menu.hidden)closeMenu(true);
    else if(app.classList.contains('focus'))setFocusMode(false);
    else if($('.filter').classList.contains('open'))actions.filter();
    else if(search.value){actions.clear();search.blur();}
    else{closeDrawers();document.activeElement.blur();}
    return;
  }
  if((field&&field.type!=='range')||ctrl||e.altKey)return;
  if(!menu.hidden){
    const all=[...menu.querySelectorAll('button')],i=all.indexOf(document.activeElement);
    if(key==='ArrowDown'||key==='ArrowUp'){e.preventDefault();menuByKeys=true;all[(i+(key==='ArrowDown'?1:i<0?0:-1)+all.length)%all.length].focus();return;}
    if(key===' '&&i>=0)return;
  }
  if(key===' '){e.preventDefault();if(!e.repeat)toggle();}
  if((key==='ArrowRight'||key==='ArrowLeft')&&field?.id!=='volume'){
    e.preventDefault();const n=key==='ArrowRight'?1:-1;
    if(!e.shiftKey)seek(position()+n*5000);else if(!e.repeat)command(n>0?'skip_next':'skip_prev');
  }
});

// The window has no frame of its own: the header drags it and the edges resize it.
const grab=e=>{if(e.button===0&&!e.target.closest('button,input,label'))send({do:'window',act:e.detail===2?'max':'drag'});};
$('header').addEventListener('mousedown',grab);
$('#edges').addEventListener('mousedown',e=>{if(e.button===0&&e.target.dataset.edge)send({do:'window',act:'resize',edge:e.target.dataset.edge});});
// Focus mode has no header: its top strip drags instead, and the window buttons show while the mouse is up there.
const STRIP=60;
$('main').addEventListener('mousedown',e=>{if(app.classList.contains('focus')&&e.clientY<STRIP)grab(e);});
document.addEventListener('mousemove',e=>{if(app.classList.contains('focus'))app.classList.toggle('nearTop',e.clientY<STRIP);},{passive:true});
document.documentElement.addEventListener('mouseleave',()=>app.classList.remove('nearTop'));

function syncSize(){
  closeMenu();
  if(innerWidth>1100)closeDrawers();else if(innerWidth>850)app.classList.remove('showLeft');
  search.placeholder=innerWidth<=620?'Search':'Search songs, artists, or albums';fitTitle();place();
}

// Engine trouble is written in the side panel; where that is hidden, it pops up instead.
let warned='',warnedAt=-1e9;
function warn(text){
  if(panelOpen()||(text===warned&&performance.now()-warnedAt<60000))return;
  warned=text;warnedAt=performance.now();toast(text,6000);
}
// One batch of songs. A list that is already full stays up until its replacement is complete.
function gotSongs(m){
  const old=cache.get(m.key),got=m.first||!old?m.songs:(old.next||old.songs).concat(m.songs);
  let l={songs:got,done:m.done,error:m.error||''};
  if(m.error&&!(m.done&&got.length)){
    l=old?.done&&old.songs.length?{...old,next:null,stale:true}:{songs:old&&old.songs.length>got.length?old.songs:got,done:false,error:m.error};
    if(l.done&&selection.key===m.key)toast(m.error);
  }else if(!m.done&&old&&((old.done&&old.songs.length)||got.length<old.songs.length))l={...old,next:got};
  cache.delete(m.key);cache.set(m.key,l);
  // Old searches are only worth keeping for the Back button.
  const found=[...cache.keys()].filter(k=>k.startsWith('search:')&&k!==selection.key);
  found.slice(0,Math.max(0,found.length-20)).forEach(k=>cache.delete(k));
  if(selection.key===m.key){renderHero();renderSongs();}
  if(m.done&&source?.key===m.key)renderLibrary();
}
function gotPlayer(m){
  const was=player,p=m.player,now=performance.now(),next=p.track.uri!==was.track.uri;
  const track=JSON.stringify(was.track)!==JSON.stringify(p.track),holdVolume=volumeDrag||now-volumeAt<HOLD;
  const holdSeek=!next&&now-seekAt<HOLD&&Math.abs(p.position_ms-position())>1500;
  held=holdSeek||(holdVolume&&p.volume!==was.volume)?{m:structuredClone(m),since:now}:null;
  if(holdSeek)p.position_ms=position();
  // Until the engine is signed in its volume reads 0, which only means "not known yet".
  if(holdVolume||m.starting||!p.logged_in)p.volume=was.volume;
  else if(p.volume&&p.volume!==priorVolume){priorVolume=p.volume;pref('volume',p.volume);}
  const news=(m.trouble||'')!==trouble||!!m.starting!==starting;
  if(m.trouble&&m.trouble!==trouble)warn(m.trouble);
  const asks=noKey!==!!m.no_key;
  player=p;at=now;trouble=m.trouble||'';starting=!!m.starting;noKey=!!m.no_key;
  if(next){loved=false;sendSeek.drop();dragging=0;if(p.track.uri&&account==='ok')send({do:'liked',uri:p.track.uri});}
  if(news||asks||track||was.playing!==p.playing||was.shuffle!==p.shuffle||was.repeat!==p.repeat||was.logged_in!==p.logged_in||JSON.stringify(was.queue)!==JSON.stringify(p.queue))renderNow();
  else{if(was.volume!==p.volume)volumeUI(p.volume);updateProgress();}
  if(track||was.playing!==p.playing){markCurrent();renderLibrary();motion();}
  offerSetup();
}

// Everything Rust has to say arrives here.
window.lucid=m=>{
  if(m.type==='player')gotPlayer(m);
  else if(m.type==='setup'){codes=m;offerSetup();}
  else if(m.type==='account'){
    const who=me.id;account=m.state;if(account!=='none')sending='';
    if(m.me){me=m.me;liked.uri='spotify:user:'+me.id+':collection';}
    if(me.id!==who)cache.clear();else for(const l of cache.values())l.stale=true;
    renderLibrary();
    if(account==='ok'||account==='old'){load(selection);if(account==='ok'&&player.track.uri)send({do:'liked',uri:player.track.uri});}
    renderHero();renderSongs();renderNow();renderSetup();
  }else if(m.type==='library'){
    lib=m.library;
    if(selection.kind!=='Liked'&&selection.kind!=='Search'){const same=Object.values(lib).flat().find(g=>g.key===selection.key);if(same)selection=same;}
    renderLibrary();renderHero();
  }else if(m.type==='tracks')gotSongs(m);
  else if(m.type==='liked'){
    if(m.uri===player.track.uri&&loved!==m.on){loved=m.on;renderRight();}
    const l=likes.get(m.uri);if(l){likes.delete(m.uri);keepLiked(l.song,m.on,l.index);}
  }else if(m.type==='window'){
    focused=m.focused;document.body.classList.toggle('maximised',m.maximised);motion();
  }else if(m.type==='toast')toast(m.text);
};

tracks.addEventListener('scroll',()=>place(),{passive:true});new ResizeObserver(()=>place()).observe(tracks);
setInterval(()=>{if(player.playing&&!document.hidden)updateProgress();},500);
new ResizeObserver(fitTitle).observe($('.heroText'));
window.addEventListener('resize',syncSize);
if(pref('compact')==='on')actions.compact();
addStars();render();motion();syncSize();document.fonts.ready.then(fitTitle);

// Made-up songs and lists, only for pictures of the design taken without an account.
if(location.search.includes('demo')){
  const names=['Paper Lanterns','Low Orbit','Tin Roof','Half Past Blue','Glass Harbour','Slow Comet','Night Swim Club','Postcards','Static and Honey','North Window','Borrowed Light','Last Train Home'];
  const songs=names.map((n,i)=>({uri:'d'+i,name:n,artists:['The Long Weekend','Velvet Antenna','Ines Park'][i%3],album:['Open Late','Small Satellites','Field Notes'][i%3],cover:'',duration_ms:180000+i*7000}));
  window.lucid({type:'setup',client:'demo',redirect:''});
  window.lucid({type:'account',state:'ok',me:{name:'you',image:''}});
  window.lucid({type:'library',library:{playlists:['late drive','kitchen radio','deep work','summer 26','rain on the roof','old favourites'].map((n,i)=>({key:'p'+i,uri:'p'+i,kind:'Playlist',name:n,sub:many(12+i*9,'song'),cover:''})),albums:[],artists:[]}});
  window.lucid({type:'tracks',key:'liked',songs,first:true,done:true});
  window.lucid({type:'player',trouble:'',player:{logged_in:true,playing:true,track:songs[0],position_ms:71000,volume:55,shuffle:false,repeat:'off',queue:songs.slice(1,4)}});
}
send({do:'ready'});
