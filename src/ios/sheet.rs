use super::*;
pub(super) struct Sheet {
    pub view: Id,
    grip: Id,
    close: Id,
    back: Id,
    actions: [Id;2],
    bus_actions: bool,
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
        for direction in [4usize, 8] {
            let g = msg!(class("UISwipeGestureRecognizer"),"alloc"=>Id);
            let g = msg!(g,"initWithTarget:action:"=>Id,delegate=>Id,sel("resizeCard:")=>Id);
            msg!(g,"setDirection:"=>(),direction=>usize);
            msg!(grip,"addGestureRecognizer:"=>(),g=>Id);
            release(g);
        }
        msg!(view,"setBackgroundColor:"=>(),msg!(class("UIColor"),"systemBackgroundColor"=>Id)=>Id);
        msg!(view,"setClipsToBounds:"=>(),true=>bool);
        msg!(view,"setHidden:"=>(),true=>bool);
        let actions=[app::button(delegate,"Follow",200001),app::button(delegate,"GO",200002)];
        for b in actions{msg!(b,"setHidden:"=>(),true=>bool);}
        for child in [grip, back, close, panel, board,actions[0],actions[1]] {
            msg!(view,"addSubview:"=>(),child=>Id)
        }
        msg!(root,"addSubview:"=>(),view=>Id);
        Self {
            view,
            grip,
            close,
            back,
            root,
            actions,bus_actions:false,
            bounds,
            full: false,
        }
    }
    pub(super) unsafe fn set_back(&self, visible: bool) {
        msg!(self.back,"setHidden:"=>(),!visible=>bool);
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
        let top = if full { 60. } else { 0. };
        let w = if full { b.w } else { b.w - 20. };
        msg!(self.view,"setFrame:"=>(),Rect{x:(b.w-w)/2.,y,w,h}=>Rect);
        msg!(self.view,"setAccessibilityViewIsModal:"=>(),full=>bool);
        msg!(msg!(self.view,"layer"=>Id),"setCornerRadius:"=>(),if full{0.}else{18.}=>f64);
        msg!(self.back,"setFrame:"=>(),Rect{x:6.,y:top,w:44.,h:48.}=>Rect);
        msg!(self.grip,"setFrame:"=>(),Rect{x:54.,y:top,w:w-130.,h:48.}=>Rect);
        msg!(self.grip,"setTitle:forState:"=>(),ns(if full{"⌄  Collapse"}else{"⌃  Expand"})=>Id,0=>usize);
        msg!(self.grip,"setAccessibilityLabel:"=>(),ns(if full{"Collapse details"}else{"Expand details to full screen"})=>Id);
        msg!(self.close,"setFrame:"=>(),Rect{x:w-76.,y:top,w:72.,h:48.}=>Rect);
        let extra=if self.bus_actions{48.}else{0.};
        for (i,b) in self.actions.iter().enumerate(){
            msg!(*b,"setFrame:"=>(),Rect{x:12.+i as f64*(w-24.)/2.,y:top+48.,w:(w-24.)/2.,h:44.}=>Rect);
        }
        for v in [panel, board] {
            msg!(v,"setFrame:"=>(),Rect{x:8.,y:top+48.+extra,w:w-16.,h:h-top-48.-extra-if full{36.}else{0.}}=>Rect);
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
