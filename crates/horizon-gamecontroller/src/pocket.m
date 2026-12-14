#import <UIKit/UIKit.h>
#import <UIKit/UIGestureRecognizerSubclass.h>
#import <AVFoundation/AVFoundation.h>
#import <ImageIO/ImageIO.h>
#import <QuartzCore/QuartzCore.h>
#include <math.h>

static UIWindow *window(void) {
    for (UIScene *s in UIApplication.sharedApplication.connectedScenes)
        if ([s isKindOfClass:UIWindowScene.class] && s.activationState == UISceneActivationStateForegroundActive)
            for (UIWindow *w in ((UIWindowScene *)s).windows) if (w.isKeyWindow) return w;
    return nil;
}
static NSString *home;
static UIImageView *pointer;
static __weak UIWindow *gameWindow;
static BOOL menus;
static __weak UIWindow *launcherWindow;
static NSString *active(void) { return [home stringByAppendingPathComponent:@"custom-cursor.png"]; }
static NSString *library(void) { return [home stringByAppendingPathComponent:@"cursors"]; }
static NSInteger preference(NSString *key) { return [NSUserDefaults.standardUserDefaults integerForKey:key]; }
// Decode only when the image changes. Core Animation advances GIF frames without a game draw.
static BOOL loadImage(UIImageView *view, NSString *file) {
    [view.layer removeAllAnimations];
    view.image = nil;
    NSData *data = [NSData dataWithContentsOfFile:file options:NSDataReadingMappedIfSafe error:nil];
    if (!data.length || data.length > 2097152) return NO;
    CGImageSourceRef src = CGImageSourceCreateWithData((__bridge CFDataRef)data, NULL);
    if (!src) return NO;
    size_t n = CGImageSourceGetCount(src);
    NSMutableArray *frames = [NSMutableArray array], *times = [NSMutableArray array];
    double total = 0;
    for (size_t i=0; i<n && n<=48; i++) {
        NSDictionary *props = CFBridgingRelease(CGImageSourceCopyPropertiesAtIndex(src,i,NULL));
        double w = [props[@"PixelWidth"] doubleValue], h = [props[@"PixelHeight"] doubleValue];
        if (w<1 || h<1 || w>512 || h>512 || w*h*n>1000000) break;
        CGImageRef image = CGImageSourceCreateImageAtIndex(src,i,NULL);
        if (!image) break;
        [frames addObject:(__bridge id)image]; CGImageRelease(image);
        [times addObject:@(total)];
        total += MAX(.02,[props[@"{GIF}"][@"DelayTime"] doubleValue]);
    }
    CFRelease(src);
    if (!n || frames.count != n) return NO;
    view.image = [UIImage imageWithCGImage:(__bridge CGImageRef)frames.firstObject];
    if (n>1) {
        for (NSUInteger i=0;i<n;i++) times[i]=@([times[i] doubleValue]/total);
        CAKeyframeAnimation *a=[CAKeyframeAnimation animationWithKeyPath:@"contents"];
        a.values=frames; a.keyTimes=times; a.calculationMode=kCAAnimationDiscrete;
        a.duration=total; a.repeatCount=HUGE_VALF;
        [view.layer addAnimation:a forKey:@"cursor"];
    }
    return YES;
}
int hp_cursor(float x,float y,float size,float hx,float hy) {
    if (!NSThread.isMainThread) return 0;
    if (size<=0) { pointer.hidden=YES; return 1; }
    UIWindow *w=window(); if (!w) return 0;
    if (!pointer) {
        pointer=[UIImageView new]; pointer.userInteractionEnabled=NO;
        if (!home || !loadImage(pointer,active())) {
            pointer.image=[UIImage systemImageNamed:@"cursorarrow"];
            pointer.tintColor=UIColor.whiteColor;
            pointer.layer.shadowOpacity=.85; pointer.layer.shadowRadius=1;
            pointer.layer.shadowOffset=CGSizeMake(0,1);
        }
        pointer.layer.zPosition=1000;
    }
    if (!pointer.image || !isfinite(x) || !isfinite(y) || !isfinite(size)) return 0;
    if (pointer.superview!=w) [w addSubview:pointer];
    CGSize s=pointer.image.size;
    CGFloat scale=size*w.bounds.size.height/MAX(s.width,s.height);
    CGFloat a=s.width*scale,b=s.height*scale;
    pointer.hidden=NO;
    pointer.bounds=CGRectMake(0,0,a,b);
    pointer.center=CGPointMake(x*w.bounds.size.width+(.5-hx)*a,y*w.bounds.size.height+(.5-hy)*b);
    return 1;
}

// Five synthesized timbres. Reuse the players rather than allocate audio on each drag.
static AVAudioPlayer *sound[4];
static void tone(int kind) {
    if (!menus || !launcherWindow.isKeyWindow) return;
    NSInteger bank=preference(@"hpBank"); if (bank<0 || bank>4) return;
    if (!sound[kind]) {
        double f=(double[]){520,790,330,1120,245}[bank]*(double[]){1,.74,1.32,.58}[kind];
        int count=(int[]){1500,2300,900,3100}[kind];
        uint32_t header[]={0x46464952,36+2*count,0x45564157,0x20746d66,16,65537,24000,48000,1048578,0x61746164,2*count};
        NSMutableData *wav=[NSMutableData dataWithBytes:header length:sizeof(header)];
        [wav increaseLengthBy:count*2]; int16_t *samples=(int16_t *)((char *)wav.mutableBytes+44);
        for (int i=0;i<count;i++) {
            double t=(double)i/count, p=2*M_PI*i*f/24000*(1+(kind==1?.35:-.1)*t);
            samples[i]=5500*MIN(1,t*40)*exp(-6*t)*(sin(p)+.32*sin(p*(1.5+.52*bank)));
        }
        sound[kind]=[[AVAudioPlayer alloc] initWithData:wav error:nil];
    }
    sound[kind].currentTime=0; [sound[kind] play];
}
@interface HPObserver : UIGestureRecognizer
@property CGPoint origin;
@property BOOL moved;
@property double last;
@property NSUInteger serial;
@end
@implementation HPObserver
- (void)touchesBegan:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
    if (!menus || touches.count!=1 || self.numberOfTouches>1) { self.state=UIGestureRecognizerStateFailed; return; }
    self.origin=[touches.anyObject locationInView:self.view]; self.moved=NO;
    NSUInteger token=++self.serial;
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW,450*NSEC_PER_MSEC),dispatch_get_main_queue(),^{
        if (menus && token==self.serial && !self.moved && self.numberOfTouches) { self.moved=YES; tone(3); }
    });
}
- (void)touchesMoved:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
    CGPoint p=[touches.anyObject locationInView:self.view];
    CGFloat x=p.x-self.origin.x,y=p.y-self.origin.y;
    if (hypot(x,y)>18) {
        self.moved=YES; self.origin=p;
        if (menus && CACurrentMediaTime()-self.last>.13) { self.last=CACurrentMediaTime(); tone(fabs(x)>fabs(y)?1:2); }
    }
}
- (void)touchesEnded:(NSSet *)touches withEvent:(UIEvent *)event {
    if (menus && !self.moved) tone(0);
    self.state=UIGestureRecognizerStateFailed;
}
- (void)touchesCancelled:(NSSet *)touches withEvent:(UIEvent *)event { self.state=UIGestureRecognizerStateFailed; }
- (void)reset { self.serial++; [super reset]; }
@end
static void invalidate(void) { [pointer removeFromSuperview]; pointer=nil; }
@interface HPGallery : UIViewController
@property(nonatomic, strong) NSArray<NSString *> *files;
@property(nonatomic, strong) UIImageView *preview;
@property(nonatomic, strong) UILabel *label;
@property NSInteger index;
@end
@implementation HPGallery
- (void)show {
    self.label.text=[NSString stringWithFormat:@"%ld / %ld",(long)self.index+1,(long)self.files.count];
    loadImage(self.preview,self.files[self.index]);
}
- (void)prev { self.index=(self.index+self.files.count-1)%self.files.count; [self show]; }
- (void)next { self.index=(self.index+1)%self.files.count; [self show]; }
- (void)cancel { [self dismissViewControllerAnimated:YES completion:nil]; }
- (void)apply {
    NSData *bytes=[NSData dataWithContentsOfFile:self.files[self.index]];
    if (self.preview.image && [bytes writeToFile:active() atomically:YES]) { invalidate(); [self cancel]; }
    else self.label.text=@"Không lưu được";
}
- (UIButton *)button:(NSString *)title action:(SEL)action {
    UIButton *b=[UIButton buttonWithType:UIButtonTypeSystem]; [b setTitle:title forState:UIControlStateNormal];
    [b addTarget:self action:action forControlEvents:UIControlEventTouchUpInside]; return b;
}
- (void)viewDidLoad {
    [super viewDidLoad]; self.view.backgroundColor=UIColor.systemBackgroundColor;
    self.preview=[UIImageView new]; self.preview.contentMode=UIViewContentModeScaleAspectFit;
    self.preview.backgroundColor=UIColor.systemGrayColor;
    self.label=[UILabel new]; self.label.textAlignment=NSTextAlignmentCenter;
    UIStackView *buttons=[[UIStackView alloc] initWithArrangedSubviews:@[[self button:@"‹ Trước" action:@selector(prev)],[self button:@"Chọn" action:@selector(apply)],[self button:@"Sau ›" action:@selector(next)],[self button:@"Đóng" action:@selector(cancel)]]];
    buttons.distribution=UIStackViewDistributionFillEqually;
    UIStackView *stack=[[UIStackView alloc] initWithArrangedSubviews:@[self.label,self.preview,buttons]];
    stack.axis=UILayoutConstraintAxisVertical; stack.spacing=8; stack.translatesAutoresizingMaskIntoConstraints=NO;
    [self.view addSubview:stack]; UILayoutGuide *safe=self.view.safeAreaLayoutGuide;
    [NSLayoutConstraint activateConstraints:@[[stack.centerXAnchor constraintEqualToAnchor:safe.centerXAnchor],[stack.centerYAnchor constraintEqualToAnchor:safe.centerYAnchor],[stack.widthAnchor constraintEqualToAnchor:safe.widthAnchor multiplier:.85],[self.preview.heightAnchor constraintEqualToAnchor:safe.heightAnchor multiplier:.45],[buttons.heightAnchor constraintEqualToConstant:44]]];
    [self show];
}
@end
static void installObserver(UIWindow *w) {
    for (UIGestureRecognizer *g in w.gestureRecognizers) if ([g isKindOfClass:HPObserver.class]) return;
    HPObserver *g=[[HPObserver alloc] initWithTarget:nil action:NULL];
    g.cancelsTouchesInView=NO; g.delaysTouchesBegan=NO; g.delaysTouchesEnded=NO;
    [w addGestureRecognizer:g];
}
// Percentages use the image bounds, not the surrounding letterbox.
static int pendingHotspot;
@interface HPHotspot : UIViewController
@property(nonatomic,strong) UIImageView *image;
@property(nonatomic,strong) UIView *dot;
@property(nonatomic,strong) UILabel *readout;
@property(nonatomic,strong) UIStackView *controls;
@property CGPoint point;
@property CGRect area;
@end
@implementation HPHotspot
- (UIButton *)key:(NSString *)title tag:(NSInteger)tag {
    UIButton *b=[UIButton buttonWithType:UIButtonTypeSystem];
    b.tag=tag; [b setTitle:title forState:UIControlStateNormal];
    b.titleLabel.font=[UIFont boldSystemFontOfSize:17];
    b.backgroundColor=UIColor.tertiarySystemFillColor; b.layer.cornerRadius=10;
    [b addTarget:self action:@selector(press:) forControlEvents:UIControlEventTouchUpInside];
    return b;
}
- (void)update {
    CGFloat x=round(MAX(0,MIN(100,self.point.x))), y=round(MAX(0,MIN(100,self.point.y)));
    self.point=CGPointMake(x,y);
    self.dot.center=CGPointMake(self.area.origin.x+self.area.size.width*x/100,self.area.origin.y+self.area.size.height*y/100);
    self.readout.text=[NSString stringWithFormat:@"X %.0f%%    Y %.0f%%",x,y];
}
- (void)press:(UIButton *)b {
    CGPoint p=self.point;
    switch (b.tag) {
        case 1:p.x--;break; case 2:p.x++;break; case 3:p.y--;break; case 4:p.y++;break;
        case 5:p=CGPointZero;break;
        case 6:pendingHotspot=1+(int)p.x+101*(int)p.y; [self dismissViewControllerAnimated:YES completion:nil];return;
        default:[self dismissViewControllerAnimated:YES completion:nil];return;
    }
    self.point=p; [self update];
}
- (void)movePoint:(UIGestureRecognizer *)g {
    CGPoint p=[g locationInView:self.view]; CGRect r=self.area;
    if (r.size.width<=0 || r.size.height<=0) return;
    self.point=CGPointMake((p.x-r.origin.x)*100/r.size.width,(p.y-r.origin.y)*100/r.size.height);
    [self update];
}
- (void)viewDidLoad {
    [super viewDidLoad]; self.view.backgroundColor=UIColor.systemBackgroundColor;
    UIView *pad=[UIView new]; pad.tag=77; pad.backgroundColor=UIColor.systemGrayColor;
    pad.layer.cornerRadius=14; [self.view addSubview:pad];
    [pad addGestureRecognizer:[[UITapGestureRecognizer alloc] initWithTarget:self action:@selector(movePoint:)]];
    [pad addGestureRecognizer:[[UIPanGestureRecognizer alloc] initWithTarget:self action:@selector(movePoint:)]];
    self.image=[UIImageView new]; [self.view addSubview:self.image];
    if (!loadImage(self.image,active())) self.image.image=[UIImage systemImageNamed:@"cursorarrow"];
    self.dot=[[UIView alloc] initWithFrame:CGRectMake(0,0,22,22)]; self.dot.userInteractionEnabled=NO;
    self.dot.layer.cornerRadius=11; self.dot.layer.borderWidth=3; self.dot.layer.borderColor=UIColor.systemRedColor.CGColor;
    self.dot.layer.shadowColor=UIColor.blackColor.CGColor; self.dot.layer.shadowOpacity=1; self.dot.layer.shadowRadius=2;
    self.dot.layer.shadowOffset=CGSizeZero; [self.view addSubview:self.dot];
    UIView *center=[[UIView alloc] initWithFrame:CGRectMake(9,9,4,4)]; center.backgroundColor=UIColor.whiteColor;
    center.layer.cornerRadius=2; [self.dot addSubview:center];
    self.readout=[UILabel new]; self.readout.textAlignment=NSTextAlignmentCenter;
    UILabel *title=[UILabel new]; title.text=@"Kéo vòng tròn đến điểm bấm"; title.adjustsFontSizeToFitWidth=YES; title.textAlignment=NSTextAlignmentCenter;
    UIStackView *arrows=[[UIStackView alloc] initWithArrangedSubviews:@[[self key:@"←" tag:1],[self key:@"↑" tag:3],[self key:@"↓" tag:4],[self key:@"→" tag:2]]];
    UIStackView *actions=[[UIStackView alloc] initWithArrangedSubviews:@[[self key:@"Hủy" tag:0],[self key:@"Lưu" tag:6]]];
    for (UIStackView *row in @[arrows,actions]) {row.spacing=6;row.distribution=UIStackViewDistributionFillEqually;}
    self.controls=[[UIStackView alloc] initWithArrangedSubviews:@[title,self.readout,arrows,[self key:@"Đặt lại hitbox" tag:5],actions]];
    self.controls.axis=UILayoutConstraintAxisVertical; self.controls.spacing=6;
    self.controls.distribution=UIStackViewDistributionFillEqually; [self.view addSubview:self.controls];
}
- (void)viewDidLayoutSubviews {
    [super viewDidLayoutSubviews];
    CGRect b=CGRectInset(self.view.safeAreaLayoutGuide.layoutFrame,12,12);
    CGRect pad,ctrl; BOOL wide=b.size.width>b.size.height;
    CGRectDivide(b,&ctrl,&pad,wide?MIN(310,b.size.width*.44):MIN(260,b.size.height*.46),wide?CGRectMaxXEdge:CGRectMaxYEdge);
    self.controls.frame=CGRectInset(ctrl,6,6); [self.view viewWithTag:77].frame=pad;
    CGSize s=self.image.image.size; CGFloat scale=MIN((pad.size.width-36)/MAX(1,s.width),(pad.size.height-36)/MAX(1,s.height));
    self.area=CGRectMake(CGRectGetMidX(pad)-s.width*scale/2,CGRectGetMidY(pad)-s.height*scale/2,s.width*scale,s.height*scale);
    self.image.frame=self.area; [self update];
}
@end

int hp_ui(int action,const char *path) {
    if (!NSThread.isMainThread) return 0;
    if (path) home=[NSString stringWithUTF8String:path];
    if (action==13) { int value=pendingHotspot; pendingHotspot=0; return value; }
    if (action>=1000 && action<=11200) {
        UIViewController *root=window().rootViewController;
        if (!root || root.presentedViewController) return 0;
        HPHotspot *editor=[HPHotspot new];
        editor.point=CGPointMake((action-1000)%101,(action-1000)/101);
        editor.modalPresentationStyle=UIModalPresentationFullScreen;
        [root presentViewController:editor animated:YES completion:nil]; return 1;
    }
    if (action==1) return (int)preference(@"hpBank");
    if (action==2) return UIAccessibilityIsReduceMotionEnabled() ? 3 : (int)preference(@"hpMotion");
    if (action==10) {
        menus=NO;
        for (UIGestureRecognizer *g in launcherWindow.gestureRecognizers.copy)
            if ([g isKindOfClass:HPObserver.class]) [launcherWindow removeGestureRecognizer:g];
        launcherWindow=nil;
        for (int i=0;i<4;i++) [sound[i] stop];
        pointer.hidden=YES;
        return 1;
    }
    UIWindow *w=window();
    switch(action) {
        case 3: {
            [NSUserDefaults.standardUserDefaults setInteger:(preference(@"hpBank")+1)%6 forKey:@"hpBank"];
            for (int i=0;i<4;i++) sound[i]=nil; tone(0); break;
        }
        case 4: [NSUserDefaults.standardUserDefaults setInteger:(preference(@"hpMotion")+1)%4 forKey:@"hpMotion"]; break;
        case 5: {
            HPGallery *gallery=[HPGallery new]; NSMutableArray *paths=[NSMutableArray array];
            for (NSString *file in [[NSFileManager.defaultManager contentsOfDirectoryAtPath:library() error:nil] sortedArrayUsingSelector:@selector(compare:)])
                if ([file hasSuffix:@".cursor"]) [paths addObject:[library() stringByAppendingPathComponent:file]];
            if (!paths.count && [NSFileManager.defaultManager fileExistsAtPath:active()]) [paths addObject:active()];
            if (!paths.count) {
                UIAlertController *a=[UIAlertController alertControllerWithTitle:@"Chưa có con trỏ" message:@"Chọn PNG/GIF trước." preferredStyle:UIAlertControllerStyleAlert];
                [a addAction:[UIAlertAction actionWithTitle:@"OK" style:UIAlertActionStyleDefault handler:nil]];
                [w.rootViewController presentViewController:a animated:YES completion:nil]; break;
            }
            gallery.files=paths; gallery.index=paths.count-1;
            [w.rootViewController presentViewController:gallery animated:YES completion:nil]; break;
        }
        case 6: invalidate(); break;
        case 7: gameWindow=w; invalidate(); break;
        case 8: invalidate(); [gameWindow makeKeyAndVisible]; gameWindow=nil; break;
        case 9: launcherWindow=w; menus=YES; installObserver(w); break;
    }
    return 1;
}

#import <sys/utsname.h>
void hp_machine(char *out, size_t len) {
    struct utsname sys;
    if (uname(&sys)==0) strlcpy(out,sys.machine,len);
}

#import <sys/resource.h>
double hp_process_time(void) {
    struct rusage r;
    if (getrusage(RUSAGE_SELF, &r)) return -1;
    return r.ru_utime.tv_sec + r.ru_stime.tv_sec + (r.ru_utime.tv_usec + r.ru_stime.tv_usec)*1e-6;
}
int hp_cores(void) { return (int)NSProcessInfo.processInfo.processorCount; }
