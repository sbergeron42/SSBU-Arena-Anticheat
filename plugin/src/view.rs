//! What the stage card says, from the Arena's state. No game access, so host tests cover it; card.rs puts it on screen.
use crate::model::{self,Category,StageMode,State,stages};

#[derive(Clone,Copy,Debug,PartialEq)]
pub enum Tone {Muted,Good,Warning,Bad}
#[derive(Clone,Copy,Debug,PartialEq)]
pub enum Pick {None,Random,Stage(u64),Other}
#[derive(Clone,Debug,PartialEq)]
pub struct Player {
    pub station:usize,pub name:String,pub pick:Pick,
    /// Changing a pick takes a player out of the ring and entering it sends the pick, so outside the ring a pick may be an old
    /// one. card.rs sets this from the tokens.
    pub sure:bool,
}
#[derive(Clone,Debug,PartialEq)]
pub struct Card {
    pub head:String,pub tone:Tone,pub note:String,
    /// The eight legal stages, on or off; None when only words make sense.
    pub strip:Option<[bool;8]>,
    /// Everyone in the room, when players choose stages here; empty in an Arena whose stages are random.
    pub players:Vec<Player>,
    /// Waiting spots 5 to 8 are where the card goes, so it moves and picks show by pointing at a player.
    pub corner_taken:bool,
}
/// Top edge and height in the lobby's 1920 x 1080 reference coordinates.
pub fn card_vertical(corner_taken: bool, strip: bool, rows: usize) -> (f32, f32) {
    let height = 50.0 + if strip { 46.0 } else { 0.0 } + rows as f32 * 49.0;
    if corner_taken {
        return (104.0, height);
    }
    // Move the small-room card down 10 px. Trim 3 px of bottom padding
    // to leave a gap above the Change Fighter tooltip at y=889.
    (888.0 - height, height - 3.0)
}

#[test]
fn small_room_card_clears_ring_and_fighter_tooltip() {
    for players in 2..=4 {
        for strip in [true, false] {
            let rows = (players + 1) / 2;
            let (top, height) = card_vertical(false, strip, rows);
            let last_text_bottom = 45.0 + if strip { 46.0 } else { 0.0 }
                + (rows - 1) as f32 * 49.0 + 44.0;
            assert!(height - last_text_bottom >= 7.0);
            assert!(top >= 694.0);
            assert_eq!(top + height, 885.0);
        }
    }
    assert_eq!(card_vertical(false, true, 1), (743.0, 142.0));
    assert_eq!(card_vertical(false, true, 2), (694.0, 191.0));
    assert_eq!(card_vertical(true, true, 0), (104.0, 96.0));
    assert_eq!(card_vertical(true, false, 0), (104.0, 50.0));
}

/// The legal stages in the card's order: their mask bits.
pub const LEGAL:[i32;8]=[1,115,3,40,44,85,79,114];
pub const RANDOM:u64=0xf1f1e484c;
/// A live pool sample older than this says nothing.
const STALE:u64=2000;

pub fn stage_of(bit:i32)->Option<(u64,&'static str)>{stages::STAGES.iter().find(|s|s.2==bit&&s.3).map(|s|(s.0,s.1))}
/// Names that fit the card.
pub fn short(name:&str)->String{
    let s=match name{"Pokemon Stadium 2"=>"PS2","Kalos Pokemon League"=>"Kalos","Small Battlefield"=>"Small BF","Final Destination"=>"Final Dest.",n=>n.trim()};
    if s.chars().count()<=15{s.into()}else{s.chars().take(14).collect::<String>().trim_end().to_string()+"..."}
}
/// Whether a token at this place (from the screen's center, up positive) stands in the ring.
pub fn in_ring(x:f32,y:f32)->bool{(-400.0..=300.0).contains(&x)&&(-80.0..=310.0).contains(&y)}
pub fn pick_name(p:Pick)->&'static str{match p{Pick::None=>"No pick yet",Pick::Random=>"Random",Pick::Other=>"Custom stage",Pick::Stage(h)=>model::name(h)}}

/// `own`: this console's station and the stage it has set, which nobody sends back to it.
pub fn card(s:&State,now:u64,own:Option<(usize,u64)>)->Card{
    let mut c=Card{head:String::new(),tone:Tone::Muted,note:String::new(),strip:None,players:Vec::new(),corner_taken:s.member_bits&!0xf!=0};
    let pool=if s.pool_live&&now.saturating_sub(s.pool_at)>=STALE{None}else{s.pool};
    match pool{
        None=>c.head="Checking stages...".into(),
        Some(mask)=>{
            let(missing,extra)=model::compare(mask);let off=missing.count_ones();
            if extra!=0{
                let n=extra.count_ones();c.tone=Tone::Bad;c.head=format!("{n} extra stage{} on",if n==1{""}else{"s"});
                if n==1{c.note=LEGAL_NAME(extra);}else if off!=0{c.note=format!("{off} legal off");}
            }else{
                c.head=format!("{}/8 legal",8-off);c.tone=if off==0{Tone::Good}else{Tone::Warning};
                c.strip=Some(core::array::from_fn(|i|mask>>LEGAL[i]&1!=0));
                c.note=match off{0=>String::new(),1=>format!("{} is off",LEGAL_NAME(missing)),n=>format!("{n} are off")};
            }
        }
    }
    if s.mode==StageMode::Choice&&now.saturating_sub(s.sample_at)<STALE{
        for(i,m)in s.members.iter().enumerate(){
            if i>=8||s.member_bits&(1<<i)==0||m.key==0||s.members[..i].iter().any(|p|p.key==m.key){continue;}
            let len=m.name.iter().position(|c|*c==0).unwrap_or(m.name.len());
            let name:String=String::from_utf16_lossy(&m.name[..len]).chars().filter(|c|!c.is_control()).collect();
            let raw=match own{Some((st,raw))if st==i=>Some(raw),_ if m.choices[0].sequence>0=>Some(m.choices[0].original),_=>None};
            let pick=match raw{None=>Pick::None,Some(raw)=>match model::category(raw){Category::Random=>Pick::Random,Category::Explicit(h)=>Pick::Stage(h),Category::Unknown=>Pick::Other}};
            c.players.push(Player{station:i,name:if name.is_empty(){format!("Player {}",i+1)}else{name},pick,sure:true});
        }
    }
    c
}
#[allow(non_snake_case)]
fn LEGAL_NAME(mask:u128)->String{stage_of(mask.trailing_zeros() as i32).map_or("A stage".into(),|s|s.1.trim().into())}

/// Text for the log and status file.
pub fn describe(c:&Card)->String{
    let mut t=format!("{:?}: {} {}",c.tone,c.head,c.note);
    for p in &c.players{t+=&format!("\n{}: {}",p.name,pick_name(p.pick));}
    t
}

#[cfg(test)]
mod tests{
    use super::*;use crate::model::Observation;
    const TOWN:u64=0x6900000000000000|0x144e6d100c;
    fn room()->State{let mut s=State::EMPTY;s.enter([65;5]);s.sample_pool(stages::LEGAL_MASK,100);s.member_bits=1;s.sample_at=100;s.member(0,1,[65;12]);s}
    #[test]fn the_strip_is_the_legal_eight(){let mask=LEGAL.iter().fold(0u128,|m,b|m|1<<b);assert_eq!(mask,stages::LEGAL_MASK);assert!(LEGAL.iter().all(|b|stage_of(*b).is_some()));}
    #[test]fn all_legal(){let c=card(&room(),100,None);assert_eq!((c.head.as_str(),c.tone,c.note.as_str(),c.strip),("8/8 legal",Tone::Good,"",Some([true;8])));assert!(!c.corner_taken);}
    #[test]fn one_off_is_named(){let mut s=room();s.sample_pool(stages::LEGAL_MASK&!(1<<114),100);let c=card(&s,100,None);assert_eq!((c.head.as_str(),c.note.as_str()),("7/8 legal","Hollow Bastion is off"));assert_eq!(c.strip.unwrap().iter().filter(|x|!**x).count(),1);assert!(!c.strip.unwrap()[7]);}
    #[test]fn several_off_are_counted(){let mut s=room();s.sample_pool(0,100);let c=card(&s,100,None);assert_eq!((c.head.as_str(),c.note.as_str()),("0/8 legal","8 are off"));}
    #[test]fn extras_are_words_only(){let mut s=room();s.sample_pool(u128::MAX,100);let c=card(&s,100,None);assert_eq!((c.head.as_str(),c.tone,c.strip),("107 extra stages on",Tone::Bad,None));
        s.sample_pool(stages::LEGAL_MASK|1<<4,100);let c=card(&s,100,None);assert_eq!((c.head.as_str(),c.note.as_str()),("1 extra stage on","Peach's Castle"));}
    #[test]fn an_old_sample_is_never_a_pass(){let c=card(&room(),2100,None);assert_eq!((c.tone,c.strip),(Tone::Muted,None));assert!(c.players.is_empty());}
    #[test]fn picks_only_where_players_choose(){
        let mut s=room();s.observe_mode(4);assert!(card(&s,100,Some((0,TOWN))).players.is_empty());
        let mut s=room();s.observe_mode(0);s.member_bits=3;s.member(1,2,[66;12]);
        let c=card(&s,100,Some((0,TOWN)));assert_eq!(c.players.iter().map(|p|p.pick).collect::<Vec<_>>(),[Pick::Stage(0x144e6d100c),Pick::None]);
        s.receive(1,0,Observation{original:0x6900000f1f1e484c,..Observation::EMPTY});assert_eq!(card(&s,100,None).players[1].pick,Pick::Random);
    }
    #[test]fn a_high_place_takes_the_corner_even_with_few_players(){let mut s=room();s.member_bits=0b100001;assert!(card(&s,100,None).corner_taken);s.member_bits=0b1111;assert!(!card(&s,100,None).corner_taken);}
    #[test]fn the_ring_holds_only_its_own_spots(){
        let at=|x:f32,y:f32|in_ring(x-960.0,540.0-y);   // spots from the lobby's layout and from captures
        for(x,y)in [(742.0,448.0),(1062.0,448.0),(742.0,334.0),(1060.0,555.0),(620.0,450.0),(808.0,450.0),(1184.0,450.0)]{assert!(at(x,y));}
        for(x,y)in [(1410.0,225.0),(1539.0,325.0),(1463.0,845.0),(1430.0,505.0),(364.0,305.0),(232.0,698.0)]{assert!(!at(x,y));}
    }
    #[test]fn names_fit(){for s in stages::STAGES.iter().filter(|s|s.3){assert!(short(s.1).chars().count()<=17,"{}",s.1);assert!(s.1.is_ascii(),"{}",s.1);}}
}
