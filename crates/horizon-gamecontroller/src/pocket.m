#include <string.h>
#import <UIKit/UIKit.h>
#import <UIKit/UIGestureRecognizerSubclass.h>
#import <AVFoundation/AVFoundation.h>
#import <ImageIO/ImageIO.h>
#import <QuartzCore/QuartzCore.h>
#include <math.h>
#import <Metal/Metal.h>
#import <mach/mach.h>

// Public APIs only; no private Metal HUD switch or GPU counter entitlement.
void hp_metrics(uint64_t *out) {
    static id<MTLDevice> device;
    static dispatch_once_t once;
    dispatch_once(&once, ^{ device = MTLCreateSystemDefaultDevice(); });
    if (device) out[0] = device.currentAllocatedSize;
    task_vm_info_data_t vm = {0};
    mach_msg_type_number_t count = TASK_VM_INFO_COUNT;
    if (task_info(mach_task_self(), TASK_VM_INFO, (task_info_t)&vm, &count) == KERN_SUCCESS
        && count >= TASK_VM_INFO_REV1_COUNT) out[1] = vm.phys_footprint;
    out[2] = (uint64_t)NSProcessInfo.processInfo.thermalState;
    if (NSThread.isMainThread) out[3] = (uint64_t)UIScreen.mainScreen.maximumFramesPerSecond;
    out[4] = NSProcessInfo.processInfo.lowPowerModeEnabled ? 1 : 0;
}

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
typedef int (*HPCursorImport)(const char *, const char *);
static HPCursorImport cursorImport;
void hp_set_cursor_import(HPCursorImport callback) { cursorImport=callback; }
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
// Passive preview only. Rust owns hit testing, clicks, and the final position.
// winit iOS uses the UITouch address as its id; compare tokens, never dereference them.
static uint64_t dragToken;
static CGFloat dragGain;
static CGPoint dragOffset;
static BOOL previewing;
@interface HPTrackpad : UIGestureRecognizer
@end
@implementation HPTrackpad
- (BOOL)canPreventGestureRecognizer:(UIGestureRecognizer *)other { return NO; }
- (BOOL)canBePreventedByGestureRecognizer:(UIGestureRecognizer *)other { return NO; }
- (void)touchesBegan:(NSSet *)touches withEvent:(UIEvent *)event {}
- (void)touchesMoved:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
    if (!dragToken || pointer.hidden || pointer.window != self.view || !pointer.window.isKeyWindow) return;
    for (UITouch *t in touches) {
        if ((uintptr_t)(__bridge void *)t != dragToken) continue;
        CGPoint a=[t previousLocationInView:self.view], b=[t locationInView:self.view];
        CGSize size=self.view.bounds.size;
        CGPoint p=pointer.center;
        p.x=dragOffset.x+fmin(size.width,fmax(0,p.x-dragOffset.x+(b.x-a.x)*dragGain));
        p.y=dragOffset.y+fmin(size.height,fmax(0,p.y-dragOffset.y+(b.y-a.y)*dragGain));
        pointer.center=p;
        previewing=YES;
    }
}
- (void)touchesEnded:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
    for (UITouch *t in touches) if ((uintptr_t)(__bridge void *)t == dragToken) {
        dragToken=0; previewing=NO;
    }
    if (touches.count >= self.numberOfTouches) self.state=UIGestureRecognizerStateFailed;
}
- (void)touchesCancelled:(NSSet *)touches withEvent:(UIEvent *)event {
    dragToken=0; previewing=NO; self.state=UIGestureRecognizerStateFailed;
}
@end
void hp_track(uint64_t token,float gain) {
    if (!NSThread.isMainThread) return;
    if (dragToken!=token) previewing=NO;
    dragToken=token;
    dragGain=isfinite(gain)?fmin(4,fmax(.1,gain)):1;
}
static void installTrackpad(UIWindow *w) {
    for (UIGestureRecognizer *g in w.gestureRecognizers) if ([g isKindOfClass:HPTrackpad.class]) return;
    HPTrackpad *g=[[HPTrackpad alloc] initWithTarget:nil action:NULL];
    g.cancelsTouchesInView=NO; g.delaysTouchesBegan=NO; g.delaysTouchesEnded=NO;
    [w addGestureRecognizer:g];
}
// Same role names as the archive importer. Only the active image animates.
static NSArray<NSString *> *roles(void) {
    return @[@"arrow",@"pointer",@"text",@"blocked",@"vertical",@"horizontal",@"drag"];
}
static NSString *rolePath(NSInteger role) {
    return role ? [home stringByAppendingPathComponent:[NSString stringWithFormat:@"cursor-%@.png",roles()[role]]] : active();
}
static NSString *symbol(NSInteger role) {
    return @[@"cursorarrow",@"hand.point.up.left.fill",@"text.cursor",@"nosign",@"arrow.up.and.down",@"arrow.left.and.right",@"hand.raised.fill"][role];
}
static NSInteger desiredRole, shownRole=-1;
static CGPoint rolePoint(NSInteger role) {
    NSInteger n=preference([@"hpPoint-" stringByAppendingString:roles()[role]])-1;
    if (n<0) return role==1 ? CGPointMake(15,10) : CGPointMake(50,50);
    return CGPointMake(n%101,n/101);
}
static CGPoint shownPoint;
static NSCache<NSNumber *,UIImageView *> *templates;
static void setRole(void) {
    if (!templates) { templates=[NSCache new]; templates.countLimit=4; }
    UIImageView *source=[templates objectForKey:@(desiredRole)];
    if (!source) {
        source=[UIImageView new];
        if (!home || !loadImage(source,rolePath(desiredRole))) {
            source.image=[UIImage systemImageNamed:symbol(desiredRole)] ?: [UIImage systemImageNamed:@"cursorarrow"];
        }
        [templates setObject:source forKey:@(desiredRole)];
    }
    [pointer.layer removeAnimationForKey:@"cursor"];
    pointer.image=source.image;
    CAAnimation *animation=[source.layer animationForKey:@"cursor"];
    if (animation) [pointer.layer addAnimation:animation forKey:@"cursor"];
    shownRole=desiredRole;
    shownPoint=rolePoint(shownRole);
}
int hp_cursor(float x,float y,float size,float hx,float hy) {
    if (!NSThread.isMainThread) return 0;
    if (size<=0) { hp_track(0,1); if (pointer && !pointer.hidden) pointer.hidden=YES; return 1; }
    UIWindow *w=pointer.window;
    if (!w.isKeyWindow) w=window();
    if (!w) return 0;
    if (!pointer) {
        pointer=[UIImageView new]; pointer.userInteractionEnabled=NO;
        pointer.tintColor=UIColor.whiteColor;
        pointer.layer.shadowOpacity=.85; pointer.layer.shadowRadius=1;
        pointer.layer.shadowOffset=CGSizeMake(0,1);
        shownRole=-1;
        pointer.layer.zPosition=1000;
    }
    BOOL changed=shownRole!=desiredRole;
    if (changed) setRole();
    if (shownRole) { hx=shownPoint.x/100.; hy=shownPoint.y/100.; }
    if (!pointer.image || !isfinite(x) || !isfinite(y) || !isfinite(size)) return 0;
    if (pointer.superview!=w) { installTrackpad(w); [w addSubview:pointer]; }
    if (previewing && dragToken) {
        if (!changed) return 1;
        // Keep the live click location fixed while swapping differently sized sprites.
        x=(pointer.center.x-dragOffset.x)/MAX(w.bounds.size.width,1);
        y=(pointer.center.y-dragOffset.y)/MAX(w.bounds.size.height,1);
    }
    CGSize s=pointer.image.size;
    CGFloat scale=size*w.bounds.size.height/MAX(s.width,s.height);
    CGFloat a=s.width*scale,b=s.height*scale;
    dragOffset=CGPointMake((.5-hx)*a,(.5-hy)*b);
    CGRect bounds=CGRectMake(0,0,a,b);
    CGPoint center=CGPointMake(x*w.bounds.size.width+(.5-hx)*a,y*w.bounds.size.height+(.5-hy)*b);
    if (pointer.hidden) pointer.hidden=NO;
    if (!CGRectEqualToRect(pointer.bounds,bounds)) pointer.bounds=bounds;
    if (!CGPointEqualToPoint(pointer.center,center)) pointer.center=center;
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
static void invalidate(void) { [templates removeAllObjects]; hp_track(0,1); [pointer removeFromSuperview]; pointer=nil; }
static void editRole(UIViewController *parent,NSInteger role);
@interface HPGallery : UIViewController <UIDocumentPickerDelegate>
@property(nonatomic,strong) NSArray<NSString *> *files;
@property(nonatomic,strong) UIImageView *preview;
@property(nonatomic,strong) UILabel *label;
@property(nonatomic,strong) UIStackView *tiles;
@property NSInteger index, selected;
- (void)pick;
- (void)assignAll:(BOOL)all;
@end
@implementation HPGallery
- (NSString *)name:(NSInteger)i {
    return @[@"Thường", @"Nhấn nút", @"Nhập chữ", @"Bị chặn", @"Đổi cao", @"Đổi rộng", @"Kéo thả"][i];
}
- (void)refreshTiles {
    for (UIButton *tile in self.tiles.arrangedSubviews) {
        BOOL chosen=tile.tag==self.selected;
        UIImage *image=nil;
        NSString *path=rolePath(tile.tag);
        if ([NSFileManager.defaultManager fileExistsAtPath:path]) {
            CGImageSourceRef src=CGImageSourceCreateWithURL((__bridge CFURLRef)[NSURL fileURLWithPath:path],NULL);
            if (src) {
                NSDictionary *opts=@{(__bridge NSString *)kCGImageSourceCreateThumbnailFromImageAlways:@YES,(__bridge NSString *)kCGImageSourceThumbnailMaxPixelSize:@72};
                CGImageRef thumb=CGImageSourceCreateThumbnailAtIndex(src,0,(__bridge CFDictionaryRef)opts);
                if (thumb) { image=[UIImage imageWithCGImage:thumb scale:3 orientation:UIImageOrientationUp]; CGImageRelease(thumb); }
                CFRelease(src);
            }
        }
        UIButtonConfiguration *cfg=tile.configuration;
        cfg.image=image ?: [UIImage systemImageNamed:symbol(tile.tag)] ?: [UIImage systemImageNamed:@"cursorarrow"];
        cfg.baseBackgroundColor=chosen?UIColor.systemMintColor:UIColor.secondarySystemBackgroundColor;
        cfg.baseForegroundColor=chosen?UIColor.blackColor:UIColor.labelColor;
        tile.configuration=cfg;
    }
}
- (void)show {
    self.label.text=[NSString stringWithFormat:@"%@   ·   Ảnh %ld / %ld",[self name:self.selected],(long)self.index+1,(long)self.files.count];
    loadImage(self.preview,self.files[self.index]);
}
- (void)choose:(UIButton *)sender {
    self.selected=sender.tag;
    [self refreshTiles];
    if (loadImage(self.preview,rolePath(self.selected))) {
        self.label.text=[NSString stringWithFormat:@"%@   ·   Ảnh đang dùng",[self name:self.selected]];
        self.index=-1;
    } else {
        self.preview.image=[UIImage systemImageNamed:symbol(self.selected)] ?: [UIImage systemImageNamed:@"cursorarrow"];
        self.label.text=[NSString stringWithFormat:@"%@   ·   Mặc định — chọn ảnh bằng ‹  ›",[self name:self.selected]];
        self.index=-1;
    }
}
- (void)prev { if (!self.files.count) { [self pick]; return; } self.index=self.index<=0?(NSInteger)self.files.count-1:self.index-1; [self show]; }
- (void)next { if (!self.files.count) { [self pick]; return; } self.index=(self.index+1)%self.files.count; [self show]; }
- (void)cancel { [self dismissViewControllerAnimated:YES completion:nil]; }
- (void)defaults {
    [NSFileManager.defaultManager removeItemAtPath:rolePath(self.selected) error:nil];
    [NSUserDefaults.standardUserDefaults removeObjectForKey:[@"hpPoint-" stringByAppendingString:roles()[self.selected]]];
    invalidate(); [self choose:(UIButton *)self.tiles.arrangedSubviews[self.selected]];
}
- (void)edit { editRole(self,self.selected); }
- (void)assignAll:(BOOL)all {
    if (self.index<0) { [self next]; self.label.text=@"Chọn ảnh bằng ‹  › rồi nhấn Gán"; return; }
    NSData *data=[NSData dataWithContentsOfFile:self.files[self.index]];
    if (!self.preview.image || !data.length || data.length>2097152) { self.label.text=@"Không đọc được ảnh"; return; }
    BOOL ok=YES;
    for (NSInteger i=0;i<7;i++) if (all || i==self.selected) {
        if (![data writeToFile:rolePath(i) atomically:YES]) ok=NO;
    }
    invalidate(); [self refreshTiles];
    self.label.text=ok?(all?@"Đã gán cho cả 7 kiểu":[NSString stringWithFormat:@"Đã gán · %@",[self name:self.selected]]):@"Không lưu được một số ảnh";
}
- (void)pick {
    UIDocumentPickerViewController *picker=[[UIDocumentPickerViewController alloc] initWithDocumentTypes:@[@"public.item"] inMode:UIDocumentPickerModeImport];
    picker.delegate=self;
    [self presentViewController:picker animated:YES completion:nil];
}
- (void)documentPicker:(UIDocumentPickerViewController *)controller didPickDocumentsAtURLs:(NSArray<NSURL *> *)urls {
    NSURL *url=urls.firstObject;
    if (!url || !cursorImport) return;
    NSFileManager *fm=NSFileManager.defaultManager;
    [fm createDirectoryAtPath:library() withIntermediateDirectories:YES attributes:nil error:nil];
    NSString *path=[library() stringByAppendingPathComponent:[NSString stringWithFormat:@"%@-%@.cursor", NSUUID.UUID.UUIDString,roles()[self.selected]]];
    if (!cursorImport(url.path.UTF8String,path.UTF8String) || !loadImage(self.preview,path)) {
        [fm removeItemAtPath:path error:nil];
        self.label.text=@"PNG/GIF/ANI/CUR không hợp lệ hoặc quá lớn";
        return;
    }
    self.files=[self.files arrayByAddingObject:path]; self.index=self.files.count-1;
    [self assignAll:NO];
}
- (void)apply { [self assignAll:NO]; }
- (void)allRoles {
    UIAlertController *alert=[UIAlertController alertControllerWithTitle:@"Gán cho cả 7 kiểu?" message:@"Ảnh này sẽ thay thế các con trỏ hiện tại." preferredStyle:UIAlertControllerStyleAlert];
    [alert addAction:[UIAlertAction actionWithTitle:@"Hủy" style:UIAlertActionStyleCancel handler:nil]];
    [alert addAction:[UIAlertAction actionWithTitle:@"Gán tất cả" style:UIAlertActionStyleDefault handler:^(UIAlertAction *action){ [self assignAll:YES]; }]];
    [self presentViewController:alert animated:YES completion:nil];
}
- (UIButton *)button:(NSString *)title action:(SEL)action {
    UIButtonConfiguration *cfg=[UIButtonConfiguration filledButtonConfiguration];
    cfg.title=title; cfg.baseBackgroundColor=action==@selector(apply)?UIColor.systemMintColor:UIColor.secondarySystemBackgroundColor;
    cfg.baseForegroundColor=action==@selector(apply)?UIColor.blackColor:UIColor.labelColor;
    cfg.contentInsets=NSDirectionalEdgeInsetsMake(3,2,3,2); cfg.cornerStyle=UIButtonConfigurationCornerStyleMedium;
    UIButton *b=[UIButton buttonWithConfiguration:cfg primaryAction:nil];
    b.titleLabel.adjustsFontSizeToFitWidth=YES; b.titleLabel.minimumScaleFactor=.6;
    [b addTarget:self action:action forControlEvents:UIControlEventTouchUpInside]; return b;
}
- (void)viewDidLoad {
    [super viewDidLoad]; self.view.backgroundColor=UIColor.systemBackgroundColor;
    self.tiles=[UIStackView new]; self.tiles.spacing=6; self.tiles.distribution=UIStackViewDistributionFillEqually;
    for (NSInteger i=0;i<7;i++) {
        UIButton *tile=[self button:[self name:i] action:@selector(choose:)]; tile.tag=i;
        UIButtonConfiguration *cfg=tile.configuration; cfg.imagePlacement=NSDirectionalRectEdgeTop; cfg.imagePadding=5;
        cfg.preferredSymbolConfigurationForImage=[UIImageSymbolConfiguration configurationWithPointSize:19];
        tile.configuration=cfg; [self.tiles addArrangedSubview:tile];
    }
    [self refreshTiles];
    self.preview=[UIImageView new]; self.preview.contentMode=UIViewContentModeScaleAspectFit;
    self.preview.backgroundColor=UIColor.secondarySystemBackgroundColor; self.preview.tintColor=UIColor.systemMintColor;
    self.preview.layer.cornerRadius=16; self.preview.clipsToBounds=YES;
    self.label=[UILabel new]; self.label.textAlignment=NSTextAlignmentCenter; self.label.font=[UIFont systemFontOfSize:14 weight:UIFontWeightMedium];
    self.label.adjustsFontSizeToFitWidth=YES;
    UIStackView *stage=[[UIStackView alloc] initWithArrangedSubviews:@[[self button:@"‹" action:@selector(prev)],self.preview,[self button:@"›" action:@selector(next)]]]; stage.spacing=8;
    for (UIView *v in @[stage.arrangedSubviews.firstObject,stage.arrangedSubviews.lastObject]) [v.widthAnchor constraintEqualToConstant:46].active=YES;
    UIStackView *buttons=[[UIStackView alloc] initWithArrangedSubviews:@[[self button:@"+ Ảnh" action:@selector(pick)],[self button:@"Gán ảnh" action:@selector(apply)],[self button:@"Gán tất cả" action:@selector(allRoles)],[self button:@"Điểm bấm" action:@selector(edit)],[self button:@"Đặt lại" action:@selector(defaults)],[self button:@"Đóng" action:@selector(cancel)]]];
    buttons.distribution=UIStackViewDistributionFillEqually; buttons.spacing=6;
    UIStackView *stack=[[UIStackView alloc] initWithArrangedSubviews:@[self.tiles,stage,self.label,buttons]];
    stack.axis=UILayoutConstraintAxisVertical; stack.spacing=10; stack.translatesAutoresizingMaskIntoConstraints=NO;
    [self.view addSubview:stack]; UILayoutGuide *safe=self.view.safeAreaLayoutGuide;
    [self.preview setContentCompressionResistancePriority:UILayoutPriorityDefaultLow forAxis:UILayoutConstraintAxisVertical];
    [self.preview setContentCompressionResistancePriority:UILayoutPriorityDefaultLow forAxis:UILayoutConstraintAxisHorizontal];
    [NSLayoutConstraint activateConstraints:@[[stack.centerXAnchor constraintEqualToAnchor:safe.centerXAnchor],[stack.centerYAnchor constraintEqualToAnchor:safe.centerYAnchor],[stack.widthAnchor constraintEqualToAnchor:safe.widthAnchor multiplier:.94],[self.tiles.heightAnchor constraintEqualToConstant:66],[stage.heightAnchor constraintEqualToAnchor:safe.heightAnchor multiplier:.39],[buttons.heightAnchor constraintEqualToConstant:42]]];
    if (self.files.count) [self show]; else [self choose:(UIButton *)self.tiles.arrangedSubviews.firstObject];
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
@property NSInteger role;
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
        case 6:
            if (self.role) {
                [NSUserDefaults.standardUserDefaults setInteger:1+(int)p.x+101*(int)p.y forKey:[@"hpPoint-" stringByAppendingString:roles()[self.role]]];
                shownRole=-1;
            } else pendingHotspot=1+(int)p.x+101*(int)p.y; [self dismissViewControllerAnimated:YES completion:nil];return;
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
    if (!loadImage(self.image,rolePath(self.role))) self.image.image=[UIImage systemImageNamed:symbol(self.role)] ?: [UIImage systemImageNamed:@"cursorarrow"];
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

static void editRole(UIViewController *parent,NSInteger role) {
    HPHotspot *editor=[HPHotspot new]; editor.role=role;
    editor.point=role?rolePoint(role):CGPointZero;
    editor.modalPresentationStyle=UIModalPresentationFullScreen;
    [parent presentViewController:editor animated:YES completion:nil];
}
int hp_ui(int action,const char *path) {
    if (action==6 && !NSThread.isMainThread) { dispatch_async(dispatch_get_main_queue(), ^{invalidate();}); return 1; }
    if (!NSThread.isMainThread) return 0;
    if (action>=20 && action<=26) { desiredRole=action-20; return 1; }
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
            gallery.files=paths; gallery.index=(NSInteger)paths.count-1; gallery.modalPresentationStyle=UIModalPresentationFullScreen;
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
void hp_system_version(char *out, size_t len) {
    UIDevice *device = UIDevice.currentDevice;
    NSString *os = device.userInterfaceIdiom == UIUserInterfaceIdiomPad ? @"iPadOS" : @"iOS";
    strlcpy(out, [NSString stringWithFormat:@"%@ %@", os, device.systemVersion].UTF8String, len);
}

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

// Seven style rows (anchor, size, opacity, ink, background, X, Y), then mask.
static unsigned char savedStats[50];
static BOOL hasStats;
@interface HPStats : UIViewController {
@public unsigned char rows[50];
    NSInteger selected;
    CGPoint origin;
    UIView *canvas;
    UILabel *chips[7], *caption;
    UISegmentedControl *tabs;
    UISlider *sizeSlider, *alphaSlider;
    UISwitch *visible;
    UIStackView *panel, *header, *inkRow, *bgRow;
}
@end
@implementation HPStats
- (UIColor *)paint:(NSInteger)n {
    int rgb=(int[]){0x778399,0xffffff,0x101218,0x68ef94,0x64caff,0xffd860,0xff6969,0xc79aff}[n];
    return [UIColor colorWithRed:(rgb>>16)/255. green:((rgb>>8)&255)/255. blue:(rgb&255)/255. alpha:1];
}
- (UIStackView *)row:(NSArray *)views {
    UIStackView *r=[[UIStackView alloc] initWithArrangedSubviews:views]; r.spacing=5;
    r.distribution=UIStackViewDistributionFillEqually; return r;
}
- (UIButton *)button:(NSString *)text tag:(NSInteger)n {
    UIButton *b=[UIButton buttonWithType:UIButtonTypeSystem]; b.tag=n;
    [b setTitle:text forState:UIControlStateNormal]; b.layer.cornerRadius=7;
    b.backgroundColor=UIColor.tertiarySystemFillColor;
    [b addTarget:self action:@selector(press:) forControlEvents:UIControlEventTouchUpInside]; return b;
}
- (UIStackView *)palette:(int)base {
    UIStackView *r=[self row:@[]];
    for (int i=0;i<8;i++) {
        UIButton *b=[self button:i?@"":@"A" tag:base+i]; b.backgroundColor=[self paint:i];
        [b setTitleColor:UIColor.whiteColor forState:UIControlStateNormal];
        b.layer.borderColor=UIColor.systemOrangeColor.CGColor; [r addArrangedSubview:b];
    }
    return r;
}
- (void)refresh {
    unsigned char *v=rows+7*selected;
    tabs.selectedSegmentIndex=selected;
    sizeSlider.value=v[1]; alphaSlider.value=v[2];
    visible.enabled=selected!=0;
    int bits[]={0,2,4,1,8,16,32};
    visible.on=!selected || (rows[49]&bits[selected]);
    caption.text=[NSString stringWithFormat:@"Cỡ chữ %d%%  ·  Nền %d%%",v[1],v[2]];
    for (int i=0;i<8;i++) {
        inkRow.arrangedSubviews[i].layer.borderWidth=i==v[3]?3:0;
        bgRow.arrangedSubviews[i].layer.borderWidth=i==v[4]?3:0;
    }
    CGFloat stack[9]={0};
    for(int i=0;i<7;i++) {
        unsigned char *s=rows+7*i; UILabel *l=chips[i];
        l.hidden=i && !(rows[49]&bits[i]); if(l.hidden) continue;
        l.textColor=s[3]?[self paint:s[3]]:UIColor.whiteColor;
        l.backgroundColor=[(s[4]?[self paint:s[4]]:UIColor.blackColor) colorWithAlphaComponent:s[2]/100.];
        l.font=[UIFont monospacedDigitSystemFontOfSize:MAX(9,s[1]*.12) weight:UIFontWeightSemibold];
        l.layer.borderWidth=i==selected?2:0;
        CGFloat w=MIN(canvas.bounds.size.width,l.intrinsicContentSize.width+18),h=l.font.lineHeight+9;
        CGFloat dx=MAX(0,canvas.bounds.size.width-w),dy=MAX(0,canvas.bounds.size.height-h);
        BOOL anchored=s[5]>100;
        CGFloat x=anchored?dx*(s[0]%3)/2:dx*s[5]/100;
        CGFloat y=anchored?dy*(s[0]/3)/2+stack[s[0]]:dy*s[6]/100;
        if(anchored) stack[s[0]]+=h+2;
        l.frame=CGRectMake(x,MIN(y,dy),w,h);
    }
    [canvas bringSubviewToFront:chips[selected]];
}
- (void)press:(UIButton *)b {
    unsigned char *v=rows+7*selected;
    if (b.tag>=20) v[4]=b.tag-20;
    else if (b.tag>=10) v[3]=b.tag-10;
    else if (b.tag==1) { unsigned char def[]={0,100,70,0,0,255,255}; memcpy(v,def,7); }
    else if (b.tag==2) {
        for(int i=0;i<7;i++){rows[i*7+5]=(i%2)*100; rows[i*7+6]=(i/2)*30;}
    } else {
        if(b.tag==3){memcpy(savedStats,rows,50); hasStats=YES;}
        [self dismissViewControllerAnimated:YES completion:nil]; return;
    }
    [self refresh];
}
- (void)change:(UIControl *)sender {
    if(sender==tabs) selected=tabs.selectedSegmentIndex;
    else if(sender==sizeSlider) rows[selected*7+1]=lroundf(sizeSlider.value);
    else if(sender==alphaSlider) rows[selected*7+2]=lroundf(alphaSlider.value);
    else if(sender==visible) rows[49]^=(int[]){0,2,4,1,8,16,32}[selected];
    [self refresh];
}
- (void)pick:(UITapGestureRecognizer *)g {selected=g.view.tag; [self refresh];}
- (void)drag:(UIPanGestureRecognizer *)g {
    selected=g.view.tag; CGPoint delta=[g translationInView:canvas];
    if(g.state==UIGestureRecognizerStateBegan) [canvas bringSubviewToFront:g.view];

    if(g.state==UIGestureRecognizerStateBegan) origin=g.view.frame.origin;
    CGFloat dx=MAX(1,canvas.bounds.size.width-g.view.bounds.size.width);
    CGFloat dy=MAX(1,canvas.bounds.size.height-g.view.bounds.size.height);
    rows[selected*7+5]=round(MAX(0,MIN(100,(origin.x+delta.x)*100/dx)));
    rows[selected*7+6]=round(MAX(0,MIN(100,(origin.y+delta.y)*100/dy)));
    [self refresh];
}
- (UILabel *)label:(NSString *)text {
    UILabel *l=[UILabel new];l.text=text;l.font=[UIFont systemFontOfSize:13 weight:UIFontWeightMedium];l.adjustsFontSizeToFitWidth=YES;return l;
}
- (void)viewDidLoad {
    [super viewDidLoad];self.overrideUserInterfaceStyle=UIUserInterfaceStyleDark;
    self.view.backgroundColor=[self paint:2];
    canvas=[UIView new];canvas.backgroundColor=[UIColor colorWithRed:.12 green:.19 blue:.24 alpha:1];canvas.layer.cornerRadius=12;
    [self.view addSubview:canvas];
    NSArray *names=@[@"60 FPS · 16.7 ms",@"CPU 7 ms",@"GPU 6 ms",@"iPhone · Metal",@"RAM 920 MB",@"Chunks 64",@"Nhiệt: ổn"];
    for(int i=0;i<7;i++) {
        UILabel *l=[self label:names[i]];chips[i]=l;l.tag=i;l.textAlignment=NSTextAlignmentCenter;
        l.layer.cornerRadius=6;l.layer.masksToBounds=YES;l.layer.borderColor=UIColor.systemOrangeColor.CGColor;
        l.userInteractionEnabled=YES;[canvas addSubview:l];
        [l addGestureRecognizer:[[UIPanGestureRecognizer alloc] initWithTarget:self action:@selector(drag:)]];
        [l addGestureRecognizer:[[UITapGestureRecognizer alloc] initWithTarget:self action:@selector(pick:)]];
    }
    tabs=[[UISegmentedControl alloc] initWithItems:@[@"FPS",@"CPU",@"GPU",@"Máy",@"RAM",@"World",@"Nhiệt"]];
    sizeSlider=[UISlider new];sizeSlider.minimumValue=60;sizeSlider.maximumValue=200;
    alphaSlider=[UISlider new];alphaSlider.maximumValue=100; visible=[UISwitch new];
    for(UIControl *c in @[tabs,sizeSlider,alphaSlider,visible]) [c addTarget:self action:@selector(change:) forControlEvents:UIControlEventValueChanged];
    caption=[self label:@""];inkRow=[self palette:10];bgRow=[self palette:20];
    header=[self row:@[[self button:@"Hủy" tag:0],[self label:@"HUD · Số liệu mẫu"],[self button:@"Tách ô" tag:2],[self button:@"Lưu" tag:3]]];
    [self.view addSubview:header];[self.view addSubview:tabs];
    panel=[self row:@[[self row:@[[self label:@"Hiện ô"],visible,[self button:@"Đặt lại" tag:1]]],caption,[self row:@[[self label:@"Cỡ chữ"],sizeSlider]],[self row:@[[self label:@"Độ hiện nền"],alphaSlider]],[self label:@"Màu chữ · A = tự động"],inkRow,[self label:@"Màu nền"],bgRow]];
    panel.axis=UILayoutConstraintAxisVertical;panel.spacing=2;[self.view addSubview:panel];
}
- (void)viewDidLayoutSubviews {
    [super viewDidLayoutSubviews];CGRect r=CGRectInset(self.view.safeAreaLayoutGuide.layoutFrame,10,5);
    header.frame=CGRectMake(r.origin.x,r.origin.y,r.size.width,34);
    tabs.frame=CGRectMake(r.origin.x,r.origin.y+39,r.size.width,30);
    r.origin.y+=76;r.size.height-=76;CGRect a,b;BOOL wide=r.size.width>r.size.height;
    CGRectDivide(r,&a,&b,wide?MIN(320,r.size.width*.45):MIN(300,r.size.height*.5),wide?CGRectMaxXEdge:CGRectMaxYEdge);
    panel.frame=CGRectInset(a,5,0);canvas.frame=CGRectInset(b,4,0);[self refresh];
}
@end
int hp_stats(unsigned char *data,int poll) {
    if(!NSThread.isMainThread) return 0;
    if(poll){if(!hasStats)return 0;memcpy(data,savedStats,50);hasStats=NO;return 1;}
    UIViewController *root=window().rootViewController;
    if(!root||root.presentedViewController)return 0;
    HPStats *editor=[HPStats new];memcpy(editor->rows,data,50);
    editor.modalPresentationStyle=UIModalPresentationFullScreen;
    [root presentViewController:editor animated:YES completion:nil];return 1;
}

// Key text goes directly from a secure UIKit field to the existing Keychain hook.
typedef int (*HPProviderSave)(const char *,const char *,const char *,int);
int hp_provider(const char *endpoint,const char *model,int anthropic,int saved,int vi,HPProviderSave save) {
    if (!NSThread.isMainThread) return 0;
    UIViewController *root=window().rootViewController;
    if (!root || root.presentedViewController) return 0;
    NSString *message=saved ? (vi?@"Đã lưu khóa. Để trống để giữ khóa hiện tại.":@"Key saved. Leave blank to keep it.") : (vi?@"Khóa được lưu trong Keychain.":@"Keys are stored in Keychain.");
    UIAlertController *a=[UIAlertController alertControllerWithTitle:vi?@"Nhà cung cấp AI":@"AI provider" message:message preferredStyle:UIAlertControllerStyleAlert];
    NSArray *values=@[[NSString stringWithUTF8String:endpoint],[NSString stringWithUTF8String:model],@""];
    NSArray *labels=@[@"https://…",@"Model",@"API key"];
    for (int i=0;i<3;i++) [a addTextFieldWithConfigurationHandler:^(UITextField *f){
        f.placeholder=labels[i]; f.text=values[i]; f.secureTextEntry=(i==2);
        f.autocorrectionType=UITextAutocorrectionTypeNo; f.autocapitalizationType=UITextAutocapitalizationTypeNone;
        f.keyboardType=i==0?UIKeyboardTypeURL:UIKeyboardTypeASCIICapable;
    }];
    __weak UIAlertController *weakAlert=a;
    void (^apply)(int)=^(int mode){
        NSArray<UITextField *> *fields=weakAlert.textFields;
        if (fields.count!=3) return;
        int result=save(fields[0].text.UTF8String,fields[1].text.UTF8String,fields[2].text.UTF8String,mode);
        fields[2].text=@"";
        NSString *msg=result==1?(vi?@"Đã lưu":@"Saved"):result==2?(vi?@"Hãy xóa khóa cũ trước khi đổi máy chủ.":@"Remove the existing key before changing endpoint."):(vi?@"Không lưu được. Kiểm tra HTTPS, model và Keychain.":@"Save failed. Check HTTPS, model and Keychain.");
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW,400*NSEC_PER_MSEC),dispatch_get_main_queue(),^{
            if (root.presentedViewController) return;
            UIAlertController *notice=[UIAlertController alertControllerWithTitle:@"AI" message:msg preferredStyle:UIAlertControllerStyleAlert];
            [notice addAction:[UIAlertAction actionWithTitle:@"OK" style:UIAlertActionStyleDefault handler:nil]];
            [root presentViewController:notice animated:YES completion:nil];
        });
    };
    for(int i=0;i<2;i++) {
        NSString *name=i?@"Anthropic Messages":@"OpenAI compatible";
        UIAlertAction *action=[UIAlertAction actionWithTitle:[(vi?@"Lưu · ":@"Save · ") stringByAppendingString:name] style:UIAlertActionStyleDefault handler:^(UIAlertAction *sender){apply(i);}];
        [a addAction:action]; if(i==anthropic) a.preferredAction=action;
    }
    if(saved) [a addAction:[UIAlertAction actionWithTitle:vi?@"Xóa API key":@"Remove API key" style:UIAlertActionStyleDestructive handler:^(UIAlertAction *sender){apply(2);}]];
    [a addAction:[UIAlertAction actionWithTitle:vi?@"Hủy":@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
    [root presentViewController:a animated:YES completion:nil]; return 1;
}

// One finite UIKit background assertion shared by all queued transfers.
// Expiry must end the assertion immediately; iOS may suspend the workers.
void hp_pack_transfer(int delta) {
    dispatch_async(dispatch_get_main_queue(), ^{
        static NSInteger active = 0;
        static UIBackgroundTaskIdentifier token;
        UIApplication *app = UIApplication.sharedApplication;
        if (delta > 0 && active++ == 0) {
            token = [app beginBackgroundTaskWithName:@"Starling pack downloads" expirationHandler:^{
                UIBackgroundTaskIdentifier old = token;
                token = UIBackgroundTaskInvalid;
                if (old != UIBackgroundTaskInvalid) [app endBackgroundTask:old];
            }];
        } else if (delta < 0 && active > 0 && --active == 0) {
            UIBackgroundTaskIdentifier old = token;
            token = UIBackgroundTaskInvalid;
            if (old != UIBackgroundTaskInvalid) [app endBackgroundTask:old];
        }
    });
}
