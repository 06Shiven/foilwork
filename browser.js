"use strict";
const $ = id => document.getElementById(id);
const enc = new TextEncoder(), dec = new TextDecoder();
let wasm, state, selected="", mode="select", kind="", anchor=null, drag=null, view;
const status = text => $("status").textContent=text;
const escapeHtml = s => String(s).replace(/[&<>"']/g,c=>({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;"}[c]));
function call(message){
  const bytes=enc.encode(JSON.stringify(message)), ptr=wasm.reserve_input(bytes.length);
  if(!ptr)throw Error("Project exceeds the 2 MB input limit");
  new Uint8Array(wasm.memory.buffer,ptr,bytes.length).set(bytes);
  const result=wasm.dispatch();
  const data=JSON.parse(dec.decode(new Uint8Array(wasm.memory.buffer,result,wasm.output_len())));
  if(data.error)throw Error(data.error);
  return data;
}
function apply(message){
  try{
    state=call(message);render();
    try{localStorage.setItem("foilwork.board.v1",JSON.stringify(state.board))}catch{status("Browser storage unavailable · save a project file")}
    return true;
  }catch(e){status(e.message);return false}
}
function render(){
  const b=state.board;
  $("board").innerHTML=state.svg;
  $("title").textContent=$("name").value=b.name;
  $("width").value=b.size[0];$("height").value=b.size[1];$("clearance").value=b.clearance;
  $("undo").disabled=!state.undo;$("redo").disabled=!state.redo;
  $("stats").textContent=b.parts.length+" components   ·   "+b.tracks.length+" tracks   ·   "+b.vias.length+" vias";
  $("count").textContent=state.report.total;
  $("issues").innerHTML=state.report.total?state.report.issues.map(s=>"<p>"+escapeHtml(s)+"</p>").join(""):"✓ No issues in implemented checks";
  $("nets").replaceChildren(...[...new Set([...b.parts.flatMap(p=>p.nets),...b.tracks.map(t=>t.net),...b.vias.map(v=>v.net)])].sort().map(n=>new Option(n,n)));
  $("airwires").innerHTML=state.report.airwires.map(([a,b])=>'<line x1="'+a[0]+'" y1="'+a[1]+'" x2="'+b[0]+'" y2="'+b[1]+'" stroke="#d5edab" stroke-width=".12" stroke-dasharray=".5 .4"/>').join("");
  $("gridOverlay").setAttribute("width",b.size[0]);$("gridOverlay").setAttribute("height",b.size[1]);
  library();inspect();layers();
}
function layers(){
  for(const [i,id] of ["front","back"].entries()){
    for(const item of $("board").querySelectorAll(".layer"+i)) item.style.display=$(id).checked?"":"none";
  }
  $("airwires").style.display=$("air").checked?"":"none";
}
function library(){
  $("library").replaceChildren(...state.kinds.filter(k=>k.toLowerCase().includes($("filter").value.toLowerCase())).map(k=>{
    const el=document.createElement("button");el.textContent=k;el.classList.toggle("active",mode==="place"&&kind===k);
    el.onclick=()=>{kind=k;setMode("place");if(k.endsWith(" SMD"))status("Click to place "+k+" on "+$("layer").selectedOptions[0].text)};return el;
  }));
}
const hints={select:"Select an object · drag to move · middle-drag to pan",route:"Click a pad to start · click bends or a destination · Esc finishes",via:"Click to place a plated via on the active net",measure:"Click two points to measure their distance",place:"Click to place the selected footprint"};
function setMode(next){if(drag)endDrag();mode=next;anchor=null;$("guide").setAttribute("points","");status(hints[mode]);document.querySelectorAll("[data-mode]").forEach(b=>b.classList.toggle("active",b.dataset.mode===mode));library()}
function inspect(){
  $("board").querySelectorAll(".chosen").forEach(e=>e.classList.remove("chosen"));
  const panel=$("inspector"),index=Number(selected.slice(1)),el=selected&&$("board").querySelector('[data-id="'+selected+'"]');
  if(!el){selected="";panel.textContent="Select a footprint, track or via.";return}
  el.classList.add("chosen");
  if(selected[0]==="p"){
    const p=state.board.parts[index];
    panel.innerHTML='<strong>'+escapeHtml(p.kind)+'</strong><label>Reference<input id="ref"></label><label>Value<input id="value"></label>'+p.nets.map((_,i)=>'<label>Pad '+(i+1)+' net<input class="pinNet" list="nets"></label>').join("")+'<button id="update">Apply</button><button id="rotate">Rotate</button>';
    $("ref").value=p.reference;$("value").value=p.value;
    const pins=[...panel.querySelectorAll(".pinNet")];pins.forEach((e,i)=>e.value=p.nets[i]);
    $("update").onclick=()=>apply({op:"edit",index,part:{...p,reference:$("ref").value,value:$("value").value,nets:pins.map(e=>e.value)}});
    $("rotate").onclick=()=>apply({op:"rotate",index});
  }else{
    const isVia=selected[0]==="v",obj=isVia?state.board.vias[index]:state.board.tracks[index];
    panel.textContent=(isVia?"Via":"Track")+" · "+obj.net+" · "+(isVia?obj.diameter:obj.width)+" mm ";
  }
  const del=document.createElement("button");del.textContent="Delete";del.onclick=remove;panel.append(del);
}
function remove(){if(selected){const id=selected;selected="";apply({op:"delete",id})}}
function fit(){const [w,h]=state.board.size;view=[-w*.12,-h*.12,w*1.24,h*1.24];camera()}
function camera(){$("canvas").setAttribute("viewBox",view.join(" "))}
function zoom(f,p){p=p||[view[0]+view[2]/2,view[1]+view[3]/2];if(view[2]*f<2||view[2]*f>5000)return;view=[p[0]+(view[0]-p[0])*f,p[1]+(view[1]-p[1])*f,view[2]*f,view[3]*f];camera()}
function world(e){const p=new DOMPoint(e.clientX,e.clientY).matrixTransform($("canvas").getScreenCTM().inverse());return [p.x,p.y]}
function snap(e){
  const exact=e.target.closest("[data-x]");if(exact)return [+exact.dataset.x,+exact.dataset.y];
  const step=+$("grid").value;return world(e).map(v=>+(Math.round(v/step)*step).toFixed(5));
}
function guide(points){$("guide").setAttribute("points",points.map(p=>p.join(",")).join(" "))}
function dragDelta(e){
  const step=+$("grid").value;
  return world(e).map((v,i)=>Math.round((v-drag.start[i])/step)*step);
}
function endDrag(){
  if(!drag)return;
  const previous=drag;
  drag=null;
  if(previous.element){
    if(previous.transform===null)previous.element.removeAttribute("transform");
    else previous.element.setAttribute("transform",previous.transform);
  }
  const canvas=$("canvas");
  canvas.classList.remove("dragging");
  if(canvas.hasPointerCapture(previous.pointer))canvas.releasePointerCapture(previous.pointer);
}
$("canvas").onpointerdown=e=>{
  if(drag)return;
  if(e.button===1||e.shiftKey){e.preventDefault();drag={pan:true,pointer:e.pointerId,start:[e.clientX,e.clientY],view:[...view],scale:$("canvas").getScreenCTM().a};$("canvas").setPointerCapture(e.pointerId);return}
  if(e.button!==0)return;
  const p=snap(e),net=e.target.closest("[data-net]")?.dataset.net;
  if(mode==="select"){
    selected=e.target.closest("[data-id]")?.dataset.id||"";inspect();
    if(selected){
      const element=e.target.closest("[data-id]");
      drag={id:selected,element,transform:element.getAttribute("transform"),start:world(e),pointer:e.pointerId};
      $("canvas").classList.add("dragging");
      $("canvas").setPointerCapture(e.pointerId);
    }
  }else if(mode==="place"){apply({op:"place",kind,at:p,bottom:$("layer").value==="1"})}
  else if(mode==="via"){apply({op:"via",via:{at:p,net:$("net").value,diameter:+$("dia").value,drill:+$("drill").value}})}
  else if(mode==="route"){
    const side=e.target.closest("[data-layer]")?.dataset.layer;
    if(side!==undefined && side!==$("layer").value){status("Switch to the pad’s copper layer to route here");return}
    if(!anchor){if(net)$("net").value=net;anchor=p;status("Routing "+$("net").value+" · choose the next point")}
    else if(net&&net!==$("net").value)status("Destination belongs to "+net+" · change the pad net in the inspector");
    else if(apply({op:"route",a:anchor,b:p,width:+$("trace").value,layer:+$("layer").value,net:$("net").value,bend:$("bend").checked})){anchor=net?null:p;guide([])}
  }else if(mode==="measure"){
    if(!anchor){anchor=p;guide([p,p])}else{guide([anchor,p]);status("Distance "+Math.hypot(p[0]-anchor[0],p[1]-anchor[1]).toFixed(3)+" mm");anchor=null}
  }
};
$("canvas").onpointermove=e=>{
  if(drag && e.pointerId!==drag.pointer)return;
  if(drag?.pan){view[0]=drag.view[0]-(e.clientX-drag.start[0])/drag.scale;view[1]=drag.view[1]-(e.clientY-drag.start[1])/drag.scale;camera();return}
  const p=snap(e);$("coords").textContent=p.map(v=>v.toFixed(2)).join(", ")+" mm";
  if(drag){
    const [dx,dy]=dragDelta(e);
    drag.element.setAttribute("transform","translate("+dx+" "+dy+") "+(drag.transform||""));
    return;
  }
  if(anchor){
    const dx=p[0]-anchor[0],dy=p[1]-anchor[1],d=Math.min(Math.abs(dx),Math.abs(dy));
    guide(mode==="route"&&$("bend").checked?[anchor,[anchor[0]+d*Math.sign(dx),anchor[1]+d*Math.sign(dy)],p]:[anchor,p]);
  }
};
$("canvas").onpointerup=e=>{
  if(!drag||drag.pointer!==e.pointerId)return;
  const id=drag.id,delta=id&&dragDelta(e);
  endDrag();
  if(delta?.some(Boolean))apply({op:"move",id,delta});
};
$("canvas").onpointercancel=$("canvas").onlostpointercapture=e=>{
  if(drag?.pointer===e.pointerId)endDrag();
};
$("canvas").addEventListener("wheel",e=>{e.preventDefault();zoom(e.deltaY>0?1.15:1/1.15,world(e))},{passive:false});
function download(name,data,type){
  const url=URL.createObjectURL(new Blob([data],{type})),a=document.createElement("a");a.href=url;a.download=name;a.click();setTimeout(()=>URL.revokeObjectURL(url),1000);
}
function dialog(title,body){$("dialogTitle").textContent=title;$("dialogBody").replaceChildren(body);$("dialog").showModal()}
$("layer").onchange=()=>{if(mode==="route")setMode("route");if(mode==="place"&&kind.endsWith(" SMD"))status("Click to place "+kind+" on "+$("layer").selectedOptions[0].text)};
function historyOp(op){selected="";anchor=null;guide([]);apply({op})}
function replaceBoard(op,board){selected="";if(apply({op,board})){fit();setMode("select")}}
$("file").onchange=async e=>{const file=e.target.files[0];try{if(file){if(file.size>2000000)throw Error("Project exceeds 2 MB");replaceBoard("load",JSON.parse(await file.text()))}}catch(error){status(error.message)}e.target.value=""};
$("save").onclick=()=>download(state.board.name+".foil",JSON.stringify(state.board,null,2),"application/json");
$("open").onclick=()=>$("file").click();
$("new").onclick=()=>replaceBoard("new");$("demo").onclick=()=>replaceBoard("demo");
$("export").onclick=()=>{
  const files=call({op:"export"}).files,box=document.createElement("div");
  const note=document.createElement("p");note.textContent=state.report.total+" design issues. Review the copper, mask, outline and plated drill files in a CAM viewer before fabrication.";box.append(note);
  const zip=document.createElement("button");zip.className="accent";zip.textContent="Download all (.zip)";zip.onclick=()=>download("foilwork-fabrication.zip",zipFiles(files),"application/zip");box.append(zip);
  for(const [name,data] of Object.entries(files)){const b=document.createElement("button");b.textContent=name;b.onclick=()=>download(name,data,name.endsWith(".svg")?"image/svg+xml":"text/plain");box.append(b)}dialog("Export board",box);
};
$("help").onclick=()=>{const p=document.createElement("p");p.textContent="S selects, X routes, V places a via, M measures, R rotates a selected part, Delete removes it and F fits the board. Esc ends a tool. Ctrl/Cmd+Z undoes and Ctrl/Cmd+Shift+Z redoes. Scroll to zoom and Shift-drag or middle-drag to pan.";dialog("Keyboard and pointer",p)};
$("setup").onclick=()=>{if(apply({op:"setup",name:$("name").value,size:[+$("width").value,+$("height").value],clearance:+$("clearance").value}))fit()};
$("undo").onclick=()=>historyOp("undo");$("redo").onclick=()=>historyOp("redo");
$("fit").onclick=fit;$("plus").onclick=()=>zoom(.8);$("minus").onclick=()=>zoom(1.25);
$("filter").oninput=library;for(const id of ["front","back","air"])$(id).onchange=layers;
$("grid").onchange=()=>{for(const dim of ["width","height"])$("gridPattern").setAttribute(dim,$("grid").value)};
$("tools").onclick=e=>{if(e.target.dataset.mode)setMode(e.target.dataset.mode)};
document.addEventListener("keydown",e=>{
  if($("dialog").open||e.target.matches("input,select,textarea")||!state)return;
  const k=e.key.toLowerCase();
  if(e.ctrlKey||e.metaKey){if(k==="z"){e.preventDefault();historyOp(e.shiftKey?"redo":"undo")}if(k==="s"){e.preventDefault();$("save").click()}return}
  const tools={s:"select",x:"route",v:"via",m:"measure",escape:"select"};
  if(tools[k])setMode(tools[k]);else if(k==="f")fit();else if(k==="delete")remove();else if(k==="r"&&selected[0]==="p")apply({op:"rotate",index:+selected.slice(1)});
});
// Store-only ZIP records keep fabrication downloads dependency-free.
function zipFiles(files){
 const chunks=[],directory=[];let offset=0;
 function record(length,fields){const bytes=new Uint8Array(length),view=new DataView(bytes.buffer);for(const [at,value,size] of fields)size===4?view.setUint32(at,value,true):view.setUint16(at,value,true);return bytes}
 for(const [filename,text] of Object.entries(files)){
   const name=enc.encode(filename),data=enc.encode(text);let crc=0xffffffff;
   for(const byte of data){crc^=byte;for(let i=0;i<8;i++)crc=(crc>>>1)^((crc&1)?0xedb88320:0)}crc=(crc^0xffffffff)>>>0;
   const common=[[14,crc,4],[18,data.length,4],[22,data.length,4],[26,name.length,2]];
   const local=record(30,[[0,0x04034b50,4],[4,20,2],[12,33,2],...common]);
   chunks.push(local,name,data);
   directory.push(record(46,[[0,0x02014b50,4],[4,20,2],[6,20,2],[14,33,2],...common.map(([at,v,s])=>[at+2,v,s]),[42,offset,4]]),name);
   offset+=30+name.length+data.length;
 }
 const count=Object.keys(files).length,len=directory.reduce((a,x)=>a+x.length,0);
 return new Blob([...chunks,...directory,record(22,[[0,0x06054b50,4],[8,count,2],[10,count,2],[12,len,4],[16,offset,4]])]);
}
(async()=>{
 try{
   const binary=Uint8Array.from(atob(WASM),c=>c.charCodeAt(0));wasm=(await WebAssembly.instantiate(binary)).instance.exports;
   state=call({op:"view"});let warning="";
   try{const saved=localStorage.getItem("foilwork.board.v1");if(saved)state=call({op:"load",board:JSON.parse(saved)})}catch{warning="Could not restore local project · showing the example"}
   render();fit();setMode("select");$("grid").onchange();if(warning)status(warning);
 }catch(e){status("Unable to start editor: "+e.message)}
})();
