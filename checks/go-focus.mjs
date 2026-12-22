import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {runInNewContext} from 'node:vm';
const source=readFileSync(new URL('../web/map.js',import.meta.url),'utf8');
const start=source.indexOf(" document.addEventListener('gofocus'"),end=source.indexOf(" document.addEventListener('goposition'",start);
const moves=[],cleared=[],handlers={};
const state={goBusId:'bus',goFocus:null,goWalkFitted:false,goManualUntil:0,goFollowTimer:9,goLines:[[[57,-4],[58,-3]]],goWalkLines:[[[57,-4],[57.1,-4]]],
 cache:{buses:new Map()},models:{},render(){},bearing(){},snapPoint:()=>[58,-3],fitLines:()=>moves.push('walk'),clearTimeout:id=>cleared.push(id),
 map:{setView:(p,z)=>moves.push({kind:'set',p,z}),panTo:p=>moves.push({kind:'pan',p})},
 L:{latLng:(a,b)=>({distanceTo:p=>Math.hypot(a-p[0],b-p[1])*111195})},
 document:{addEventListener:(name,fn)=>handlers[name]=fn},Date};
runInNewContext(source.slice(start,end),state);
const focus=detail=>handlers.gofocus({detail});
focus({id:'bus',lat:57.48,lng:-4.23,riding:false,waiting:true});
assert.deepEqual(JSON.parse(JSON.stringify(moves.at(-1))),{kind:'set',p:[57.48,-4.23],z:15},'Waiting follows the actual bus, without snapping it to the future ride segment');
focus({id:'bus',lat:57.481,lng:-4.23,riding:false,waiting:true});assert.equal(moves.at(-1).kind,'pan');
state.follow=true;state.segments=[{mode:'walk'}];
const asyncFit=source.split('\n').find(line=>line.includes("if(follow&&segments[0]?.mode==='walk'"));
const waitingMoves=moves.length;runInNewContext(asyncFit,state);assert.equal(moves.length,waitingMoves,'Late walking geometry must not override waiting-bus focus');
state.goManualUntil=Date.now()+60000;const before=moves.length;
focus({id:'bus',lat:57.482,lng:-4.23,riding:false,waiting:true});assert.equal(moves.length,before,'Manual map movement pauses automatic following');
focus({id:'bus',lat:57.48,lng:-4.23,riding:false,waiting:false});assert.equal(state.goFocus,null);assert.ok(cleared.includes(9));assert.equal(moves.at(-1),'walk');
state.goManualUntil=0;focus({id:'bus',lat:57.48,lng:-4.23,riding:true});assert.deepEqual(JSON.parse(JSON.stringify(moves.at(-1).p)),[58,-3],'Riding retains route snapping');
focus(null);assert.equal(state.goBusId,null);assert.equal(state.goFocus,null);
console.log('GO camera: waiting bus, pre-boarding position, manual gestures, walking, riding and End passed');
