use super::*;
pub(super) struct Sheet {
    pub view: Id,
    grip: Id,
    close: Id,
    back: Id,
    actions: [Id;2],
    bus_actions: bool,
    stop_actions:[Id;3],
    heading:Id,
    subheading:Id,
    is_stop:bool,
    root: Id,
    bounds: Rect,
    pub full: bool,
}
impl Sheet {
    pub(super) unsafe fn new(
        root: Id,
        delegate: Id,
        bounds: Rect,
        panel: Id,
        board: Id,
        close: Id,
    ) -> Self {
        let view = new("UIView");
        let grip = msg!(class("UIButton"),"buttonWithType:"=>Id,1=>isize);
        let back = msg!(class("UIButton"),"buttonWithType:"=>Id,1=>isize);
        msg!(back,"setImage:forState:"=>(),msg!(class("UIImage"),"systemImageNamed:"=>Id,ns("chevron.left")=>Id)=>Id,0=>usize);
        msg!(back,"setAccessibilityLabel:"=>(),ns("Back to departures")=>Id);
        msg!(back,"addTarget:action:forControlEvents:"=>(),delegate=>Id,sel("back:")=>Id,64=>usize);
        msg!(back,"setHidden:"=>(),true=>bool);
        msg!(grip,"addTarget:action:forControlEvents:"=>(),delegate=>Id,sel("resizeCard:")=>Id,64=>usize);
        msg!(grip,"setAccessibilityHint:"=>(),ns("Double tap to change the size of the details panel.")=>Id);
        msg!(view,"setBackgroundColor:"=>(),msg!(class("UIColor"),"systemBackgroundColor"=>Id)=>Id);
        msg!(view,"setClipsToBounds:"=>(),true=>bool);
        msg!(view,"setHidden:"=>(),true=>bool);
        let actions=[app::button(delegate,"Follow",200001),app::button(delegate,"GO",200002)];
        for b in actions{msg!(b,"setHidden:"=>(),true=>bool);}
        let stop_actions=[app::button(delegate,"From here",4),app::button(delegate,"To here",5),app::button(delegate,"Save",6)];
        let heading=new("UILabel");let subheading=new("UILabel");
        msg!(heading,"setNumberOfLines:"=>(),2=>isize);
        msg!(heading,"setFont:"=>(),msg!(class("UIFont"),"systemFontOfSize:weight:"=>Id,17.=>f64,0.4=>f64)=>Id);
        msg!(heading,"setTextColor:"=>(),colour_ink("#192d43")=>Id);
        msg!(subheading,"setNumberOfLines:"=>(),2=>isize);
        msg!(subheading,"setFont:"=>(),msg!(class("UIFont"),"systemFontOfSize:"=>Id,12.=>f64)=>Id);
        msg!(subheading,"setTextColor:"=>(),colour_ink("#526478")=>Id);
        for label in [grip,heading,subheading] {
            msg!(label,"setUserInteractionEnabled:"=>(),true=>bool);
            let g=msg!(class("UIPanGestureRecognizer"),"alloc"=>Id);
            let g=msg!(g,"initWithTarget:action:"=>Id,delegate=>Id,sel("panCard:")=>Id);
            msg!(label,"addGestureRecognizer:"=>(),g=>Id);
            release(g);
        }
        for b in actions.into_iter().chain(stop_actions){msg!(b,"setHidden:"=>(),true=>bool);}
        for child in [grip, back, close, panel, board,actions[0],actions[1],stop_actions[0],stop_actions[1],stop_actions[2],heading,subheading] {
            msg!(view,"addSubview:"=>(),child=>Id)
        }
        msg!(root,"addSubview:"=>(),view=>Id);
        Self {
            view,
            grip,
            close,
            back,
            root,
            actions,bus_actions:false,stop_actions,heading,subheading,is_stop:false,
            bounds,
            full: false,
        }
    }
    pub(super) unsafe fn set_back(&self, visible: bool) {
        msg!(self.back,"setHidden:"=>(),!visible=>bool);
    }
    pub(super) unsafe fn set_heading(&mut self,title:&str,detail:&str,is_stop:bool){
        self.is_stop=is_stop;
        msg!(self.heading,"setText:"=>(),ns(title)=>Id);
        msg!(self.subheading,"setText:"=>(),ns(detail)=>Id);
        for b in self.stop_actions {msg!(b,"setHidden:"=>(),!is_stop=>bool);}
    }
    pub(super) unsafe fn set_bus_actions(&mut self, visible:bool){
        self.bus_actions=visible;
        for b in self.actions {msg!(b,"setHidden:"=>(),!visible=>bool);}
    }
    pub(super) unsafe fn layout(&mut self, panel: Id, board: Id, full: bool) {
        self.full = full;
        let b = self.bounds;
        let y = if full {
            0.
        } else {
            (b.h * 0.65 - 144.).max(110.)
        };
        let h = if full { b.h } else { b.h - y - 96. };
        let top = if full { msg!(self.root,"safeAreaInsets"=>Rect).x } else { 0. };
        let w = if full { b.w } else { b.w - 20. };
        msg!(self.view,"setFrame:"=>(),Rect{x:(b.w-w)/2.,y,w,h}=>Rect);
        msg!(self.view,"setAccessibilityViewIsModal:"=>(),full=>bool);
        msg!(msg!(self.view,"layer"=>Id),"setCornerRadius:"=>(),if full{0.}else{26.}=>f64);
        msg!(self.grip,"setFrame:"=>(),Rect{x:12.,y:top,w:w-24.,h:32.}=>Rect);
        msg!(self.grip,"setTitle:forState:"=>(),ns(if full{"━━━━  ⌄"}else{"━━━━  ⌃"})=>Id,0=>usize);
        msg!(self.grip,"setAccessibilityLabel:"=>(),ns(if full{"Collapse details"}else{"Expand details to full screen"})=>Id);
        let header_y=top+32.;
        let back_visible=!msg!(self.back,"isHidden"=>bool);
        let left=if back_visible{54.}else{16.};
        msg!(self.back,"setFrame:"=>(),Rect{x:8.,y:header_y,w:40.,h:44.}=>Rect);
        msg!(self.close,"setFrame:"=>(),Rect{x:w-52.,y:header_y,w:42.,h:44.}=>Rect);
        msg!(self.close,"setTitle:forState:"=>(),ns("×")=>Id,0=>usize);
        msg!(self.close,"setAccessibilityLabel:"=>(),ns("Close")=>Id);
        msg!(self.heading,"setFrame:"=>(),Rect{x:left,y:header_y,w:w-left-60.,h:42.}=>Rect);
        msg!(self.subheading,"setFrame:"=>(),Rect{x:left,y:header_y+42.,w:w-left-60.,h:24.}=>Rect);
        let has_detail=msg!(msg!(self.subheading,"text"=>Id),"length"=>usize)>0;
        let content_top=header_y+if has_detail{70.}else{48.};
        let footer=if self.bus_actions||self.is_stop {58.}else{8.};
        let safe=if full{msg!(self.root,"safeAreaInsets"=>Rect).w}else{0.};
        let accent=msg!(self.root,"tintColor"=>Id);
        let wash=msg!(accent,"colorWithAlphaComponent:"=>Id,0.10=>f64);
        for (buttons,active) in [(&self.actions[..],self.bus_actions),(&self.stop_actions[..],self.is_stop)] {
            let slot=(w-24.)/buttons.len() as f64;
            for (i,b) in buttons.iter().enumerate(){
                msg!(*b,"setHidden:"=>(),!active=>bool);
                msg!(*b,"setFrame:"=>(),Rect{x:12.+i as f64*slot,y:h-safe-52.,w:slot-6.,h:44.}=>Rect);
                msg!(*b,"setBackgroundColor:"=>(),wash=>Id);
                msg!(*b,"setTintColor:"=>(),accent=>Id);
                msg!(msg!(*b,"layer"=>Id),"setCornerRadius:"=>(),14.=>f64);
            }
        }
        for v in [panel,board] {
            msg!(v,"setFrame:"=>(),Rect{x:12.,y:content_top,w:w-24.,h:(h-content_top-footer-safe).max(40.)}=>Rect);
        }
        if full {
            msg!(self.root,"bringSubviewToFront:"=>(),self.view=>Id)
        }
    }
}
pub(super) unsafe extern "C" fn resize(_: Id, _: Id, sender: Id) {
    state(|s| {
        let full = if sender == s.sheet.grip {
            !s.sheet.full
        } else {
            msg!(sender,"direction"=>usize) == 4
        };
        if full != s.sheet.full {
            let animate = !UIAccessibilityIsReduceMotionEnabled();
            if animate {
                msg!(class("UIView"),"beginAnimations:context:"=>(),null_mut()=>Id,null_mut()=>Id);
                msg!(class("UIView"),"setAnimationDuration:"=>(),0.28=>f64);
                msg!(class("UIView"),"setAnimationBeginsFromCurrentState:"=>(),true=>bool);
                msg!(class("UIView"),"setAnimationCurve:"=>(),2=>isize);
            }
            s.sheet.layout(s.panel, s.board, full);
            if animate {
                msg!(class("UIView"),"commitAnimations"=>());
            }
        }
    });
}


pub(super) unsafe extern "C" fn pan(_:Id,_:Id,sender:Id) {
    state(|s|{
        let phase=msg!(sender,"state"=>isize);
        let translation=msg!(sender,"translationInView:"=>Size,s.sheet.root=>Id);
        let velocity=msg!(sender,"velocityInView:"=>Size,s.sheet.root=>Id);
        if phase==1||phase==2 {
            let dy=if s.sheet.full{translation.h.max(-12.)}else{translation.h.min(0.).max(-260.)};
            msg!(s.sheet.view,"setTransform:"=>(),Affine{a:1.,b:0.,c:0.,d:1.,tx:0.,ty:dy}=>Affine);
        }else if phase==3||phase==4||phase==5 {
            let full=if phase==3&&(translation.h.abs()>45.||velocity.h.abs()>400.){translation.h<0.}else{s.sheet.full};
            let animate=!UIAccessibilityIsReduceMotionEnabled();
            if animate{
                msg!(class("UIView"),"beginAnimations:context:"=>(),null_mut()=>Id,null_mut()=>Id);
                msg!(class("UIView"),"setAnimationDuration:"=>(),0.24=>f64);
                msg!(class("UIView"),"setAnimationBeginsFromCurrentState:"=>(),true=>bool);
            }
            msg!(s.sheet.view,"setTransform:"=>(),Affine{a:1.,b:0.,c:0.,d:1.,tx:0.,ty:0.}=>Affine);
            s.sheet.layout(s.panel,s.board,full);
            if animate{msg!(class("UIView"),"commitAnimations"=>());}
        }
    });
}
