//! Pure presentation state. Received observations are never certified current choices.
#[path = "stages.rs"]
pub mod stages;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Category { Unknown, Random, Explicit(u64) }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StageMode { Unknown, Choice, Random }
pub fn stage_mode(raw:u8)->StageMode {
    match raw {0=>StageMode::Choice,4..=7=>StageMode::Random,_=>StageMode::Unknown}
}
pub fn category(raw:u64)->Category {
    if raw>>56!=0x69 {return Category::Unknown;}
    let hash=raw&0xffffffffff;
    if hash==0xf1f1e484c {return Category::Random;}
    if stages::STAGES.iter().any(|s|s.0==hash&&s.3) {Category::Explicit(hash)} else {Category::Unknown}
}
pub fn name(hash:u64)-> &'static str {
    stages::STAGES.iter().find(|s|s.0==hash).map(|s|s.1).unwrap_or("Unknown stage")
}
#[cfg(test)]
pub fn mask_names(mask:u128)->String {
    stages::STAGES.iter().filter(|s|s.3 && (0..128).contains(&s.2) && mask&(1u128<<s.2)!=0)
        .map(|s|s.1).collect::<Vec<_>>().join(", ")
}
pub fn compare(mask:u128)->(u128,u128) {
    (stages::LEGAL_MASK & !mask, mask & stages::SELECTABLE_MASK & !stages::LEGAL_MASK)
}
#[derive(Clone, Copy, Debug)]
pub struct Observation {pub original:u64,pub secondary:u64,pub form:u32,pub at:u64,pub sequence:u64}
impl Observation {pub const EMPTY:Self=Self{original:0,secondary:0,form:0,at:0,sequence:0};}
#[derive(Clone, Copy)]
pub struct Member {pub key:u64,pub name:[u16;12],pub choices:[Observation;3]}
impl Member {pub const EMPTY:Self=Self{key:0,name:[0;12],choices:[Observation::EMPTY;3]};}
#[derive(Clone, Copy)]
pub struct State {
    pub active:bool,pub room:[u16;5],pub generation:u64,pub pool:Option<u128>,pub pool_at:u64,
    pub members:[Member;16],pub revision:u64,pub receive_count:u64,pub pool_count:u64,
    pub member_bits:u32,pub sample_at:u64,pub pool_live:bool,pub mode:StageMode,
}
impl State {
    pub const EMPTY:Self=Self{active:false,room:[0;5],generation:0,pool:None,pool_at:0,
        members:[Member::EMPTY;16],revision:0,receive_count:0,pool_count:0,member_bits:0,sample_at:0,pool_live:false,mode:StageMode::Unknown};
    pub fn enter(&mut self,room:[u16;5]) {
        if !self.active || self.room!=room {
            let generation=self.generation+1;let revision=self.revision+1;
            *self=Self{active:true,room,generation,revision,..Self::EMPTY};
        }
    }
    pub fn leave(&mut self){let generation=self.generation;let revision=self.revision+1;*self=Self{generation,revision,..Self::EMPTY};}
    pub fn sample_pool(&mut self,mask:u128,at:u64){
        if !self.active{return;}
        if self.pool!=Some(mask)||!self.pool_live{self.revision+=1;}
        self.pool=Some(mask);self.pool_live=true;self.pool_at=at;
    }
    pub fn observe_mode(&mut self,raw:u8){
        let mode=stage_mode(raw);
        if self.active&&self.mode==StageMode::Unknown&&mode!=StageMode::Unknown{
            self.mode=mode;self.revision+=1;
        }
    }
    pub fn member(&mut self,index:usize,key:u64,name:[u16;12]) {
        if self.members[index].key!=key {self.members[index]=Member{key,name,..Member::EMPTY};self.revision+=1;}
        self.members[index].name=name;
    }
    pub fn receive(&mut self,index:usize,slot:usize,mut value:Observation) {
        if !self.active||index>=16||slot>=3||self.members[index].key==0{return;}
        self.receive_count+=1;value.sequence=self.receive_count;
        self.members[index].choices[slot]=value;self.revision+=1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn eight_exact_stages(){assert_eq!(stages::LEGAL_MASK.count_ones(),8);assert_eq!(compare(stages::LEGAL_MASK),(0,0));}
    #[test] fn live_seven_reports_hollow_missing(){let raw=[0x0b,0,0,0,0,0x11,0,0,0,0x80,0x20,0,0,0,0x78,0];let(m,e)=compare(u128::from_le_bytes(raw));assert_eq!(mask_names(m),"Hollow Bastion");assert_eq!(e,0);}
    #[test] fn all_stages_is_not_a_pass(){let(m,e)=compare(u128::MAX);assert_eq!(m,0);assert_ne!(e,0);}
    #[test] fn defaults_are_unknown(){assert_eq!(category(Observation::EMPTY.original),Category::Unknown);assert_eq!(State::EMPTY.members[0].choices[0].sequence,0);}
    #[test] fn equal_outcome_distinct_intent(){let r=category(0x6900000f1f1e484c);let f=category(0x6900060c40bf5050);assert_eq!(r,Category::Random);assert!(matches!(f,Category::Explicit(_)));}
    #[test] fn room_change_discards_cached_data(){let mut s=State::EMPTY;s.enter([1;5]);s.pool=Some(1);s.member(0,10,[65;12]);s.receive(0,0,Observation{original:0x6900000f1f1e484c,..Observation::EMPTY});s.enter([2;5]);assert!(s.pool.is_none());assert_eq!(s.members[0].choices[0].sequence,0);}
    #[test] fn station_reuse_discards_old_choice(){let mut s=State::EMPTY;s.enter([1;5]);s.member(0,10,[65;12]);s.receive(0,0,Observation{original:0x6900000f1f1e484c,..Observation::EMPTY});s.member(0,20,[66;12]);assert_eq!(s.members[0].choices[0].sequence,0);}
    #[test] fn repeat_receive_refreshes_timestamp(){let mut s=State::EMPTY;s.enter([1;5]);s.member(0,10,[65;12]);for t in [1,99]{s.receive(0,0,Observation{at:t,..Observation::EMPTY});}assert_eq!(s.members[0].choices[0].at,99);assert_eq!(s.members[0].choices[0].sequence,2);}
    #[test] fn resident_pool_updates_without_viewer(){let mut s=State::EMPTY;s.enter([1;5]);s.sample_pool(stages::LEGAL_MASK,10);let rev=s.revision;s.sample_pool(stages::LEGAL_MASK,20);assert_eq!(s.revision,rev);assert_eq!(s.pool_at,20);assert_eq!(s.pool_count,0);s.sample_pool(0,30);assert_eq!(s.pool,Some(0));assert!(s.revision>rev);s.leave();assert!(!s.pool_live);assert!(s.pool.is_none());s.sample_pool(1,40);assert!(s.pool.is_none());}
}
