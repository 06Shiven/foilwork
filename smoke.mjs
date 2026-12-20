// Run against the same binary a user downloads, without a development server.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";
const html=readFileSync(new URL("./index.html",import.meta.url),"utf8");
const encoded=html.match(/const WASM="([A-Za-z0-9+/=]+)"/)[1];
const {instance}=await WebAssembly.instantiate(Buffer.from(encoded,"base64"));
const w=instance.exports;
function send(cmd){
  const bytes=Buffer.from(JSON.stringify(cmd)),p=w.reserve_input(bytes.length);
  new Uint8Array(w.memory.buffer,p,bytes.length).set(bytes);
  const out=w.dispatch();
  return JSON.parse(Buffer.from(w.memory.buffer,out,w.output_len()).toString());
}
let result=send({op:"view"});
assert.equal(result.report.total,0);
assert.equal(result.board.parts.length,6);
assert.match(result.svg,/R1/);
const original=result.board;
for(const kind of result.kinds)assert.ok(send({op:"place",kind,at:[9,9]}).board);
assert.equal(send({op:"undo"}).board.parts.length,original.parts.length+result.kinds.length-1);
assert.equal(send({op:"redo"}).board.parts.length,original.parts.length+result.kinds.length);
assert.equal(send({op:"load",board:original}).report.total,0);
result=send({op:"route",a:[3,2],b:[5,7],width:.4,layer:1,net:"N",bend:true});
assert.deepEqual(result.board.tracks.at(-1).a,[5,4]);
assert.ok(send({op:"load",board:{...original,version:4}}).error);
assert.equal(send({op:"view"}).board.tracks.length,original.tracks.length+2);
assert.equal(send({op:"load",board:original}).report.total,0);
const files=send({op:"export"}).files;
assert.equal(Object.keys(files).length,8);
const source=readFileSync(new URL("./browser.js",import.meta.url),"utf8");
const zipSource=source.slice(source.indexOf("function zipFiles"),source.indexOf("(async()=>"));
const zip=vm.runInNewContext(zipSource+"\nzipFiles(files)",{Blob,enc:new TextEncoder(),files});
const bytes=Buffer.from(await zip.arrayBuffer());
let pos=0;
while(bytes.readUInt32LE(pos)===0x04034b50){
  const size=bytes.readUInt32LE(pos+18), n=bytes.readUInt16LE(pos+26),start=pos+30+n;
  const name=bytes.toString("utf8",pos+30,start);
  assert.equal(bytes.toString("utf8",start,start+size),files[name]);
  pos=start+size;
}
assert.equal(bytes.readUInt32LE(pos),0x02014b50);
assert.equal(bytes.readUInt32LE(bytes.length-22),0x06054b50);
assert.equal(bytes.readUInt16LE(bytes.length-12),8);
console.log("Passed standalone WASM editing, history, validation, exports and ZIP smoke tests.");
