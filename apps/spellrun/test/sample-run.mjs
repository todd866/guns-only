// Sample the same modules as the offline game. The fitter compares these
// joint positions with recordings that are never copied into a game build.
import {pathToFileURL} from "node:url";
import {join} from "node:path";

const packed=name=>import(pathToFileURL(join(process.argv[2],name)));
const {Group,Vector3}=await packed("three.module.js");
const {aircrew}=await packed("pilot.mjs");
const root=new Group(),move=aircrew(root),rows=[];
const point=name=>root.getObjectByName(name).getWorldPosition(new Vector3()).sub(root.position);
for(let i=0;i<608;i++){
  const phase=move(new Vector3(0,0,3.2*i/120),1/120,0);
  if(i<304)continue;
  root.updateMatrixWorld(true);
  rows.push({
    phase,hip:point("pelvis").toArray(),head:point("helmet").toArray(),
    palms:["left","right"].map(side=>new Vector3(0,-1,0)
      .transformDirection(root.getObjectByName(side+" glove").matrixWorld).toArray()),
    shoulderDepth:["left","right"].map(side=>point(side+" shoulder").z-point("pelvis").z),
    arms:["left","right"].map(side=>{
      const origin=point(side+" shoulder");
      return ["forearm","glove"].map(name=>point(side+" "+name).sub(origin).toArray());
    }),
    shoulder:point("left shoulder").lerp(point("right shoulder"),.5).toArray()
  });
}
console.log(JSON.stringify(rows));
