// One back edge: rotate two integer slots; obligation is x+y constant.
fn main(){
 let mut cases=0;
 for x in -8..=8 {for y in -8..=8 {
 let mut a=[x,y];let old=a; // conventional saved temporaries + stores
 a[0]=old[1];a[1]=old[0];
 let b=[y,x]; // transition tuple
 assert_eq!(a,b); assert_eq!(b[0]+b[1],x+y);cases+=1;
 }}
 println!("swap agreement: {cases}");
 // Model an edit adding an edge but missing its invariant in a side table.
 let edges=[(2,1),(0,0)];let checks=[0];
 let detached=checks.iter().all(|&i|edges[i].0+edges[i].1==3);
 let attached=edges.iter().all(|(a,b)|a+b==3);
 assert!(detached && !attached);println!("incomplete side list accepts: {detached}; header invariant accepts: {attached}");
}