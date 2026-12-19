//! Puts the stage card and the hover bubble on screen, in the lobby's own layout, on the game's own thread. No imgui.
//! Only panes added by layout.rs are ever written; the hand's and the players' tokens are read.
#[allow(non_snake_case)]
use crate::{layout as L,log,view::{self,Pick,Tone}};
use skyline::hooks::InlineCtx;
use skyline::nn::ui2d::Pane;
use std::sync::Mutex;

/// In the lobby's object: its layout, and the stage this player has set.
const LAYOUT_AT:usize=0x2d0;const OWN_STAGE:usize=0x18f0;
const STAGE_TAG:u64=0x69<<56;
/// The picture size the lobby's own stage button uses.
const PICTURE_KIND:u32=0xd;

#[skyline::hook(offset=0x377471c,inline)]
pub unsafe fn archive_loaded(ctx:&InlineCtx){
    // Right after the game copied the archive to its final place (the Doubles mod hooks a few instructions earlier).
    let(data,size)=(crate::rd::<usize>(ctx.registers[22].x() as usize+0x168) as *mut u8,ctx.registers[23].x() as usize);
    if data.is_null()||size<0x20{return;}
    let b=core::slice::from_raw_parts_mut(data,size);
    if L::is_lobby(b){let ok=L::patch(b);*CARD.lock().unwrap_or_else(|e|e.into_inner())=Screen::NEW;log!("lobby layout {size:#x}: card panes added={ok}");}
}
#[skyline::hook(offset=0x189ccf0)]
pub unsafe fn lobby_update(scene:usize,arg:u64){original!()(scene,arg);let _=frame(scene);}

struct Screen{
    key:(usize,usize),frame:u64,
    card:usize,bg:usize,head:usize,note:usize,strip:[usize;8],pick:[usize;4],name:[usize;4],
    hover:usize,hover_bg:usize,hover_pic:usize,hover_text:usize,hand:usize,medal:[usize;8],
    /// Each token's own three bubbles: a player's message, and the game's prompts.
    bubbles:[[usize;3];8],
    shown:Option<view::Card>,over:Option<(usize,Pick,bool)>,
    /// Pictures asked for, with how often each was looked for since.
    asked:Vec<(u64,u32)>,
    /// A picture was asked for in this frame; something still waits for one, so the next frame draws again.
    requested:bool,waiting:bool,
}
impl Screen{const NEW:Self=Self{key:(0,0),frame:0,card:0,bg:0,head:0,note:0,strip:[0;8],pick:[0;4],name:[0;4],hover:0,hover_bg:0,hover_pic:0,hover_text:0,hand:0,medal:[0;8],bubbles:[[0;3];8],
    shown:None,over:None,asked:Vec::new(),requested:false,waiting:false};}
static CARD:Mutex<Screen>=Mutex::new(Screen::NEW);

unsafe fn ptr(p:usize)->Option<usize>{let q=crate::rd::<usize>(p);if q>0x10000&&q&7==0&&q<1<<39{Some(q)}else{None}}
unsafe fn call<T:Copy>(off:usize)->T{let a=crate::base()+off;core::mem::transmute_copy(&a)}
unsafe fn find(root:usize,name:&str)->usize{
    let f:extern "C" fn(usize,*const u8,bool)->usize=core::mem::transmute(crate::rd::<usize>(crate::rd::<usize>(root)+0x60));
    f(root,format!("{name}\0").as_ptr(),true)
}
unsafe fn pane<'a>(p:usize)->&'a mut Pane{&mut *(p as *mut Pane)}
unsafe fn show(p:usize,on:bool){if on{pane(p).flags|=1}else{pane(p).flags&=!1}}
const DIRTY:u8=1<<4;
unsafe fn put(p:usize,x:f32,y:f32){let a=pane(p);if a.pos_x!=x||a.pos_y!=y{a.pos_x=x;a.pos_y=y;a.flags|=DIRTY;}}
unsafe fn size(p:usize,w:f32,h:f32){let a=pane(p);a.size_x=w;a.size_y=h;a.flags|=DIRTY;}
unsafe fn words(p:usize,s:&str,c:[u8;3]){
    let f:extern "C" fn(usize,*const u8)=call(0x37a28a0);f(p,format!("{s}\0").as_ptr());
    pane(p).as_textbox().set_color(c[0],c[1],c[2],255);
}
/// The pane's place on screen, from its own and its parents' positions and scales.
unsafe fn place(p:usize)->(f32,f32){
    let mut q=p as *const Pane;let(mut x,mut y)=(0.0,0.0);
    for _ in 0..24{
        if q.is_null(){break;}let a=&*q;x=a.pos_x+x*a.scale_x;y=a.pos_y+y*a.scale_y;q=a.parent;
    }
    (x,y)
}

/// A stage's picture from the lobby's own loader. The first call asks for it, the way the lobby does when someone joins.
unsafe fn picture(s:&mut Screen,loader:usize,stage:u64)->Option<usize>{
    let i=match s.asked.iter().position(|a|a.0==stage){Some(i)=>i,None=>{
        // One new request a frame: each reads a file.
        if s.asked.len()>=130{return None;}
        if s.frame<20||s.requested{s.waiting=true;return None;}
        let hash:extern "C" fn(u64,u32)->u64=call(0x3238c50);let load:extern "C" fn(usize,*const u64,i64,u32)=call(0x323c4e0);
        let h=hash(STAGE_TAG|stage,PICTURE_KIND);let l=crate::rd::<usize>(loader);
        if h&0xffffffffff!=0{load(l,&h,crate::rd::<i32>(l+0x70) as i64,crate::rd::<u32>(l+0x68));}
        s.asked.push((stage,0));s.requested=true;s.asked.len()-1}};
    let get:extern "C" fn(usize,u64,u32)->usize=call(0x323f4a0);
    let r=get(loader,STAGE_TAG|stage,PICTURE_KIND);
    let ready=r!=0&&r!=crate::base()+0x532f4a8&&ptr(r+8).and_then(|p|ptr(p)).is_some();
    if ready{return Some(r);}
    s.asked[i].1+=1;if s.asked[i].1==120{log!("no picture for stage {stage:x}");}
    if s.asked[i].1<120{s.waiting=true;}
    None
}
unsafe fn paint(s:&mut Screen,loader:usize,p:usize,stage:Option<u64>)->bool{
    let t=match stage{Some(h)=>picture(s,loader,h),None=>None};
    if let Some(t)=t{let set:extern "C" fn(*const usize,usize)=call(0x3778b80);let w=[p,p,0,0];set(w.as_ptr(),t);}
    show(p,t.is_some());t.is_some()
}
fn stage_for(p:Pick)->Option<u64>{match p{Pick::Stage(h)=>Some(h),Pick::Random=>Some(view::RANDOM),_=>None}}
/// The game treats these as linear light, so they are darker here than they look on screen.
fn color(t:Tone)->[u8;3]{match t{Tone::Muted=>[172,219,213],Tone::Good=>[100,231,110],Tone::Warning=>[255,180,52],Tone::Bad=>[255,98,80]}}
const WHITE:[u8;3]=[255,255,255];const FADED:[u8;3]=[95,120,125];

const W:f32=446.0;const PAD:f32=16.0;
/// Lays the card out from its top-left corner down.
unsafe fn draw_card(s:&mut Screen,loader:usize,c:&view::Card){
    let players=if c.corner_taken{0}else{c.players.len().min(4)};let rows=(players+1)/2;
    let (screen_top,h)=view::card_vertical(c.corner_taken,c.strip.is_some(),rows);
    let compact=c.strip.is_none()&&rows==0&&c.note.is_empty();let w=if compact{60.0+c.head.len() as f32*13.5}else{W};
    // Bottom right above the player panel, or top left under the host's name.
    let left=if c.corner_taken{36.0-960.0}else{1886.0-960.0-w};
    let top=540.0-screen_top;
    put(s.card,left,top);size(s.bg,w,h);put(s.bg,w/2.0,-h/2.0);
    let at=|x:f32,y:f32,w:f32,h:f32|(x+w/2.0,-y-h/2.0);
    let(x,y)=at(PAD,9.0,300.0,32.0);put(s.head,x,y);words(s.head,&c.head,color(c.tone));
    words(s.note,&c.note,color(c.tone));let len=c.note.len() as f32*9.6;let(x,y)=at((w-PAD-len).max(PAD+130.0),13.0,230.0,26.0);put(s.note,x,y);show(s.note,!c.note.is_empty());
    for i in 0..8{
        let p=s.strip[i];let Some(on)=c.strip.map(|t|t[i])else{show(p,false);continue;};
        let(x,y)=at(PAD+i as f32*52.0,46.0,47.0,39.0);put(p,x,y);
        // A stage that's off stays in its place, nearly gone: the gap shows which one.
        pane(p).alpha=if on{255}else{10};let st=view::stage_of(view::LEGAL[i]).map(|s|s.0);paint(s,loader,p,st);
    }
    let y0=46.0+if c.strip.is_some(){46.0}else{0.0};
    for i in 0..4{
        let(pic,txt)=(s.pick[i],s.name[i]);let Some(pl)=c.players.get(i).filter(|_|i<players)else{show(pic,false);show(txt,false);continue;};
        let(cx,cy)=(PAD+(i%2) as f32*208.0,y0+(i/2) as f32*49.0);let(x,y)=at(cx,cy,58.0,42.0);put(pic,x,y);
        // No pick known yet: the question mark of Random, faint.
        pane(pic).alpha=if pl.pick==Pick::None{30}else if pl.sure{255}else{90};
        paint(s,loader,pic,stage_for(pl.pick).or(if pl.pick==Pick::None{Some(view::RANDOM)}else{None}));
        let(x,y)=at(cx+66.0,cy-1.0,150.0,44.0);put(txt,x,y);words(txt,&format!("{}\n{}",pl.name,view::short(view::pick_name(pl.pick))),if pl.sure{WHITE}else{FADED});show(txt,true);
    }
    show(s.head,true);show(s.card,true);
}
/// With a picture; without one it's narrower.
const BUBBLE:(f32,f32)=(352.0,92.0);const PLAIN:f32=230.0;
/// Over the player, or beside them where that would cover the header.
pub fn bubble_at(x:f32,y:f32,w:f32)->(f32,f32){
    let up=y+53.0+12.0+BUBBLE.1/2.0;
    let(bx,by)=if up+BUBBLE.1/2.0<=540.0-98.0{(x,up)}else{(x-53.0-12.0-w/2.0,y)};
    (bx.clamp(-930.0+w/2.0,930.0-w/2.0),by)
}
unsafe fn hover(s:&mut Screen,loader:usize,c:&view::Card,again:bool){
    let mut over=None;
    if c.corner_taken||cfg!(feature="lab"){
        let(hx,hy)=place(s.hand);let mut best=58.0f32*58.0;let own=crate::own_station();
        // Not for this player: their pick is in their own panel, and their token is often in the hand.
        for p in c.players.iter().filter(|p|Some(p.station)!=own){
            let m=s.medal[p.station];if m==0||pane(m).flags&1==0{continue;}
            if s.bubbles[p.station].iter().any(|b|*b!=0&&pane(*b).flags&1!=0&&pane(*b).alpha>0){continue;}
            let(x,y)=place(m);if x.abs()<1.0&&y.abs()<1.0{continue;}
            let d=(hx-x).powi(2)+(hy-y).powi(2);if d<best{best=d;over=Some((p,x,y));}
        }
    }
    let now=over.as_ref().map(|o|(o.0.station,o.0.pick,o.0.sure));
    let Some((p,x,y))=over else{if s.over.is_some(){show(s.hover,false);s.over=None;}return;};
    let stage=stage_for(p.pick);let w=if stage.is_some(){BUBBLE.0}else{PLAIN};
    let(bx,by)=bubble_at(x,y,w);put(s.hover,bx,by);
    if s.over!=now||again{
        if s.over!=now{log!("pointing at station {} at ({x:.0},{y:.0}): {}",p.station,view::pick_name(p.pick));}
        s.over=now;size(s.hover_bg,w,if stage.is_some(){BUBBLE.1}else{60.0});
        pane(s.hover_pic).alpha=if p.sure{255}else{90};paint(s,loader,s.hover_pic,stage);put(s.hover_pic,-w/2.0+10.0+58.0,0.0);
        let left=if stage.is_some(){140.0}else{24.0};put(s.hover_text,-w/2.0+left+115.0,0.0);
        words(s.hover_text,&view::short(view::pick_name(p.pick)),if p.sure{WHITE}else{FADED});show(s.hover_text,true);show(s.hover,true);
    }
}
unsafe fn frame(scene:usize)->Option<()>{
    let lobby=ptr(ptr(ptr(scene+0x58)?+0x1e8)?+0x80)?;
    let loader=ptr(lobby)?;ptr(loader)?;
    let root=ptr(ptr(ptr(lobby+LAYOUT_AT+8)?+8)?+0x18)?;
    let mut s=CARD.try_lock().ok()?;let s=&mut *s;
    if s.key!=(lobby,root){
        let f=|n:&str|find(root,n);
        *s=Screen{key:(lobby,root),card:f(L::CARD),bg:f(L::CARD_BG),head:f(L::HEAD),note:f(L::NOTE),strip:core::array::from_fn(|i|f(&format!("{}{i}",L::STAGE))),
            pick:core::array::from_fn(|i|f(&format!("{}{i}",L::PICK))),name:core::array::from_fn(|i|f(&format!("{}{i}",L::NAME))),
            hover:f(L::HOVER),hover_bg:f(L::HOVER_BG),hover_pic:f(L::HOVER_PIC),hover_text:f(L::HOVER_TEXT),hand:f("set_hand_00"),medal:core::array::from_fn(|i|f(&format!("set_medal_{i:02}"))),..Screen::NEW};
        for i in 0..8{if s.medal[i]!=0{s.bubbles[i]=core::array::from_fn(|k|find(s.medal[i],&format!("balloon_type_0{k}")));}}
        log!("lobby found: card={} hover={} hand={} tokens={}",s.card!=0,s.hover!=0,s.hand!=0,s.medal.iter().filter(|m|**m!=0).count());
    }
    if [s.card,s.bg,s.head,s.note,s.hover,s.hover_bg,s.hover_pic,s.hover_text,s.hand].contains(&0)||s.strip.contains(&0)||s.pick.contains(&0)||s.name.contains(&0){return None;}
    s.frame+=1;
    let state=*crate::STATE.try_lock().ok()?;
    if !state.active{show(s.card,false);show(s.hover,false);s.shown=None;s.over=None;return None;}
    let mut c=view::card(&state,crate::now(),crate::own_station().map(|st|(st,crate::rd::<u64>(lobby+OWN_STAGE))));
    for p in c.players.iter_mut(){
        let m=s.medal[p.station];let own=crate::own_station()==Some(p.station);
        p.sure=own||m!=0&&{let(x,y)=place(m);view::in_ring(x,y)};
    }
    #[cfg(feature="lab")]
    crate::lab::force(&mut c);
    let again=core::mem::take(&mut s.waiting);s.requested=false;
    if again||s.shown.as_ref()!=Some(&c){
        if s.shown.as_ref()!=Some(&c){log!("card: {}",view::describe(&c).replace('\n'," | "));}
        draw_card(s,loader,&c);s.shown=Some(c.clone());
    }
    hover(s,loader,&c,again);
    Some(())
}
