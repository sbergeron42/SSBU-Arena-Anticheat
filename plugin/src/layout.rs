//! Adds the stage card's and the hover bubble's panes to the Arena lobby's layout archive, in place, as it loads, so the game
//! draws them like the rest of the lobby. No game access here: the tests run on the real archive (ASC_ONLINE_BUDDY = its path).
//!
//! The archive is 23 MB, nearly all textures, so it isn't copied. Our panes need about 3.6 KB and only 1.6 KB is free before
//! the textures (0.8 KB once the Doubles mod has added its own line), so some small animation files first move into an unused
//! gap near the archive's start; the files after the layout are then packed again behind the bigger layout.
use core::convert::TryInto;
pub const CARD:&str="AscCard"; pub const CARD_BG:&str="AscCardBg"; pub const HEAD:&str="AscHead"; pub const NOTE:&str="AscNote";
pub const HOVER:&str="AscHover"; pub const HOVER_BG:&str="AscHoverBg"; pub const HOVER_PIC:&str="AscHoverPic"; pub const HOVER_TEXT:&str="AscHoverText";
/// "AscStage0".."7" the ruleset check's pictures, "AscPick0".."3" and "AscName0".."3" the players' picks.
pub const STAGE:&str="AscStage"; pub const PICK:&str="AscPick"; pub const NAME:&str="AscName";
const LAYOUT:&str="blyt/online_buddy.bflyt";
const ALIGN:usize=16;
fn u16at(b:&[u8],o:usize)->Option<usize>{Some(u16::from_le_bytes(b.get(o..o+2)?.try_into().ok()?) as usize)}
fn u32at(b:&[u8],o:usize)->Option<usize>{Some(u32::from_le_bytes(b.get(o..o+4)?.try_into().ok()?) as usize)}
fn p16(b:&mut [u8],o:usize,v:u16){b[o..o+2].copy_from_slice(&v.to_le_bytes());}
fn p32(b:&mut [u8],o:usize,v:u32){b[o..o+4].copy_from_slice(&v.to_le_bytes());}
fn pf(b:&mut [u8],o:usize,v:f32){p32(b,o,v.to_bits());}
fn up(v:usize)->usize{(v+ALIGN-1)&!(ALIGN-1)}
fn name(s:&[u8])->&[u8]{let n=&s[12..36];&n[..n.iter().position(|c|*c==0).unwrap_or(24)]}
fn rename(s:&mut [u8],n:&str){s[12..36].fill(0);s[12..12+n.len()].copy_from_slice(n.as_bytes());}
/// Hidden (card.rs shows them), centered, unturned, unscaled, `w` by `h`.
fn reset(s:&mut [u8],n:&str,center:u8,w:f32,h:f32){
    rename(s,n);s[8]=0;s[9]=center;s[10]=255;
    for(o,v)in [(44,0.0),(48,0.0),(52,0.0),(56,0.0),(60,0.0),(64,0.0),(68,1.0),(72,1.0),(76,w),(80,h)]{pf(s,o,v);}
}
fn hash(p:&str)->usize{p.bytes().fold(0u32,|h,c|h.wrapping_mul(0x65).wrapping_add(c as u32)) as usize}
fn node(b:&[u8])->Option<(usize,usize,usize)>{
    let h=hash(LAYOUT);let data=u32at(b,0xc)?;
    (0..u16at(b,0x1a)?).map(|i|0x20+i*16).find(|n|u32at(b,*n)==Some(h)).and_then(|n|Some((n,data+u32at(b,n+8)?,data+u32at(b,n+12)?)))
}
pub fn is_lobby(b:&[u8])->bool{b.get(..4)==Some(b"SARC")&&node(b).is_some()}

/// The lobby's own panes ours are copies of.
struct Parts<'a>{pic:&'a[u8],text:&'a[u8],wnd:&'a[u8],center:u8}
fn panes(p:&Parts)->Option<Vec<u8>>{
    let(pic,text,wnd)=(p.pic,p.text,p.wnd);
    // The text's name sits right after its fixed part; the window has one corner, used for all four.
    if pic.len()!=136||text.len()<0xac||u32at(text,0x64)?!=0xa8||wnd.len()!=140||u32at(wnd,0x84)?!=0x88{return None;}
    let mut out=Vec::new();
    let group=|out:&mut Vec<u8>,n:&str|{let mut g=pic[..84].to_vec();g[..4].copy_from_slice(b"pan1");p32(&mut g,4,84);reset(&mut g,n,p.center,30.0,40.0);out.extend(g);out.extend(b"pas1\x08\0\0\0");};
    let window=|out:&mut Vec<u8>,n:&str|{let mut w=wnd.to_vec();reset(&mut w,n,p.center,100.0,100.0);w[8]=1;out.extend(w);};
    let picture=|out:&mut Vec<u8>,n:&str,w,h|{let mut q=pic.to_vec();reset(&mut q,n,p.center,w,h);q[84..100].fill(255);out.extend(q);};
    let label=|out:&mut Vec<u8>,n:&str,w,h,size:f32,bytes:u16|{let mut t=text[..0xac].to_vec();reset(&mut t,n,p.center,w,h);p32(&mut t,4,0xac);
        p16(&mut t,0x54,bytes);p16(&mut t,0x56,2);p32(&mut t,0x80,0);pf(&mut t,0x70,size);pf(&mut t,0x74,size*1.672);if n.starts_with(NAME){pf(&mut t,0x7c,-8.0);}t[0xa8..0xac].fill(0);out.extend(t);};
    group(&mut out,CARD);window(&mut out,CARD_BG);
    label(&mut out,HEAD,300.0,32.0,24.0,64);label(&mut out,NOTE,230.0,26.0,18.0,80);
    for i in 0..8{picture(&mut out,&format!("{STAGE}{i}"),47.0,39.0);}
    for i in 0..4{picture(&mut out,&format!("{PICK}{i}"),58.0,42.0);label(&mut out,&format!("{NAME}{i}"),150.0,44.0,18.5,96);}
    out.extend(b"pae1\x08\0\0\0");
    group(&mut out,HOVER);window(&mut out,HOVER_BG);picture(&mut out,HOVER_PIC,116.0,76.0);label(&mut out,HOVER_TEXT,230.0,40.0,25.0,96);
    out.extend(b"pae1\x08\0\0\0");Some(out)
}
fn bigger(f:&[u8])->Option<Vec<u8>>{
    if f.get(..4)?!=b"FLYT"{return None;}
    let count=u16at(f,16)?;let mut o=u16at(f,6)?;let(mut pic,mut text,mut wnd,mut at,mut center)=(None,None,None,None,None);
    for _ in 0..count{
        let n=u32at(f,o+4)?;if n<8{return None;}let s=f.get(o..o+n)?;
        match &s[..4]{
            b"pic1" if name(s)==b"pic_gekitui"=>pic=Some(s),
            b"pic1" if name(s)==b"label_c"=>center=Some(s[9]),
            b"txt1" if name(s)==b"set_txt_00"=>text=Some(s),
            b"wnd1" if name(s)==b"pic_footer"=>wnd=Some(s),
            // Over the tokens, under the header, the player panel and every popup.
            b"pan1" if name(s)==b"ui_header"=>at=Some(o),
            b"pan1" if name(s)==CARD.as_bytes()=>return None,_=>{}}
        o+=n;
    }
    let at=at?;let added=panes(&Parts{pic:pic?,text:text?,wnd:wnd?,center:center?})?;
    let sections={let(mut o,mut n)=(0,0);while o<added.len(){o+=u32at(&added,o+4)?;n+=1;}n};
    let mut new=f[..at].to_vec();new.extend(added);new.extend(&f[at..]);
    let size=new.len() as u32;p32(&mut new,12,size);p16(&mut new,16,count as u16+sections);Some(new)
}
/// Where every moved file goes. The archive keeps its size, and no texture moves.
struct Plan{new:Vec<u8>,node:usize,start:usize,end:usize,moves:Vec<(usize,usize,usize,usize)>}
fn plan(b:&[u8])->Option<Plan>{
    let(lobby,start,old_end)=node(b)?;let new=bigger(b.get(start..old_end)?)?;let data=u32at(b,0xc)?;
    let mut files=Vec::new();   // (start, end, node)
    for i in 0..u16at(b,0x1a)?{let n=0x20+i*16;files.push((data+u32at(b,n+8)?,data+u32at(b,n+12)?,n));}
    files.sort_unstable();if files.windows(2).any(|w|w[0].1>w[1].0)||files.last()?.1>b.len(){return None;}
    let at=files.iter().position(|f|f.2==lobby)?;
    let wall=at+1+files[at+1..].iter().position(|f|f.0%0x1000==0)?;let end=files[wall].0;
    let mut need=(up(start+new.len())+files[at+1..wall].iter().map(|f|up(f.1-f.0)).sum::<usize>()).checked_sub(end).unwrap_or(0);
    // The widest unused gap outside this region.
    let(gap,gap_end)=files.windows(2).enumerate().filter(|(i,_)|*i+1<at||*i>=wall).map(|(_,w)|(up(w[0].1),w[1].0)).max_by_key(|g|g.1.saturating_sub(g.0))?;
    let mut free=gap;let mut moves=Vec::new();let mut away=Vec::new();
    let mut by_size:Vec<_>=files[at+1..wall].iter().filter(|f|b.get(f.0..f.0+4)==Some(b"FLAN")).collect();by_size.sort_by_key(|f|core::cmp::Reverse(f.1-f.0));
    for f in by_size{if need==0{break;}let n=up(f.1-f.0);if free+n<=gap_end{moves.push((f.2,f.0,f.1-f.0,free));away.push(f.2);free+=n;need=need.saturating_sub(n);}}
    if need>0||(!moves.is_empty()&&b.get(gap..free)?.iter().any(|x|*x!=0)){return None;}
    let mut o=up(start+new.len());
    for f in &files[at+1..wall]{if !away.contains(&f.2){moves.push((f.2,f.0,f.1-f.0,o));o+=up(f.1-f.0);}}
    if o>end{return None;}
    Some(Plan{new,node:lobby,start,end,moves})
}
/// Adds the panes. False, with the archive untouched, if it isn't laid out as expected or already has them.
pub fn patch(b:&mut [u8])->bool{
    let Some(p)=plan(b)else{return false;};let data=u32at(b,0xc).unwrap_or(0);
    let copies:Vec<Vec<u8>>=p.moves.iter().map(|m|b[m.1..m.1+m.2].to_vec()).collect();
    b[p.start..p.end].fill(0);b[p.start..p.start+p.new.len()].copy_from_slice(&p.new);p32(b,p.node+12,(p.start-data+p.new.len()) as u32);
    for(m,c)in p.moves.iter().zip(&copies){b[m.3..m.3+m.2].copy_from_slice(c);p32(b,m.0+8,(m.3-data) as u32);p32(b,m.0+12,(m.3-data+m.2) as u32);}
    true
}
#[cfg(test)]
mod tests{
    use super::*;
    fn files(b:&[u8])->Vec<(usize,usize,Vec<u8>)>{let d=u32at(b,0xc).unwrap();(0..u16at(b,0x1a).unwrap()).map(|i|0x20+i*16).map(|n|{let s=d+u32at(b,n+8).unwrap();(u32at(b,n).unwrap(),s,b[s..d+u32at(b,n+12).unwrap()].to_vec())}).collect()}
    fn check(old:&[u8]){
        let mut new=old.to_vec();assert!(is_lobby(old));assert!(patch(&mut new));assert_eq!(old.len(),new.len());
        let(a,b)=(files(old),files(&new));
        for(x,y)in a.iter().zip(&b){assert_eq!(x.0,y.0);assert_eq!(y.1%16,0);if x.1%0x1000==0&&x.2.len()>0x10000{assert_eq!(x.1,y.1,"a texture moved");}if x.0!=hash(LAYOUT){assert!(x.2==y.2,"another file changed");}}
        let mut order:Vec<_>=b.iter().map(|f|(f.1,f.1+f.2.len())).collect();order.sort_unstable();assert!(order.windows(2).all(|w|w[0].1<=w[1].0),"files overlap");
        let f=&b.iter().find(|f|f.0==hash(LAYOUT)).unwrap().2;assert_eq!(u32at(f,12).unwrap(),f.len());
        let(mut o,mut depth,mut ours)=(u16at(f,6).unwrap(),0,Vec::new());
        for _ in 0..u16at(f,16).unwrap(){let s=&f[o..o+u32at(f,o+4).unwrap()];match &s[..4]{b"pas1"=>depth+=1,b"pae1"=>depth-=1,_=>{}}
            if s.len()>=84&&name(s).starts_with(b"Asc"){ours.push((depth,String::from_utf8(name(s).to_vec()).unwrap()));}o+=s.len();}
        assert_eq!((o,depth),(f.len(),0));assert_eq!(ours.len(),24);
        assert_eq!(ours.iter().filter(|x|x.0==1).map(|x|x.1.as_str()).collect::<Vec<_>>(),[CARD,HOVER]);
        let again=new.clone();assert!(!patch(&mut new));assert!(again==new);
    }
    fn archive()->Vec<u8>{std::fs::read(std::env::var("ASC_ONLINE_BUDDY").expect("set ASC_ONLINE_BUDDY")).unwrap()}
    #[test]fn the_real_archive(){check(&archive());}
    /// The Doubles mod's own patch, as a stand-in of the same size: everything after the layout 0x300 further on.
    #[test]fn after_the_doubles_mod(){let mut b=archive();if let Ok(p)=std::env::var("ASC_AFTER_DTM"){b=std::fs::read(p).unwrap();}check(&b);}
    #[test]fn leaves_other_data_alone(){for bad in [&b""[..],b"SARC",&[0u8;64]]{let mut b=bad.to_vec();assert!(!patch(&mut b));assert_eq!(b,bad);}}
}
