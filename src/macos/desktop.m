#import <AppKit/AppKit.h>
#import <Carbon/Carbon.h>
#import <IOKit/ps/IOPowerSources.h>
#import <IOKit/ps/IOPSKeys.h>
#import <ServiceManagement/ServiceManagement.h>

// The Rust side uses Quartz desktop coordinates (points, top-left origin).
typedef struct { int32_t left, top, right, bottom; } RectI;
typedef struct { RectI frame, work; } Display;
typedef struct { RectI bounds; uint32_t number; bool front; } WindowInfo;

static CGFloat desktopTop(void) {
    return NSMaxY(NSScreen.screens.firstObject.frame);
}

static RectI screenRect(NSRect r, CGFloat top) {
    return (RectI){lround(NSMinX(r)), lround(top-NSMaxY(r)), lround(NSMaxX(r)), lround(top-NSMinY(r))};
}

size_t depet_displays(Display *out, size_t capacity) {
    CGFloat top = desktopTop();
    size_t count = 0;
    for (NSScreen *screen in NSScreen.screens) {
        if (count == capacity) break;
        out[count++] = (Display){screenRect(screen.frame, top), screenRect(screen.visibleFrame, top)};
    }
    return count;
}

void depet_cursor(int32_t *point) {
    NSPoint p = NSEvent.mouseLocation;
    point[0] = floor(p.x);
    point[1] = floor(desktopTop()-p.y);
}

// Use only public geometry, stacking order and process IDs. No screen capture.
size_t depet_windows(WindowInfo *out, size_t capacity) {
    @autoreleasepool {
        pid_t front = NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier;
        NSArray *list = CFBridgingRelease(CGWindowListCopyWindowInfo(
            kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements, kCGNullWindowID));
        size_t count = 0;
        for (NSDictionary *info in list) {
            if (count == capacity) break;
            pid_t pid = [info[(id)kCGWindowOwnerPID] intValue];
            if (pid == getpid() || [info[(id)kCGWindowLayer] intValue] != 0 ||
                [info[(id)kCGWindowAlpha] doubleValue] <= 0) continue;
            CGRect r;
            if (!CGRectMakeWithDictionaryRepresentation((__bridge CFDictionaryRef)info[(id)kCGWindowBounds], &r)
                || CGRectIsEmpty(r)) continue;
            RectI bounds = {lround(CGRectGetMinX(r)), lround(CGRectGetMinY(r)),
                            lround(CGRectGetMaxX(r)), lround(CGRectGetMaxY(r))};
            out[count++] = (WindowInfo){bounds, [info[(id)kCGWindowNumber] unsignedIntValue], pid == front};
        }
        return count;
    }
}

bool depet_conserve_power(void) {
    if (@available(macOS 12.0, *)) {
        if (NSProcessInfo.processInfo.lowPowerModeEnabled) return true;
    }
    CFTypeRef info = IOPSCopyPowerSourcesInfo();
    if (!info) return false;
    CFStringRef source = IOPSGetProvidingPowerSourceType(info);
    bool battery = source && CFEqual(source, CFSTR(kIOPSBatteryPowerValue));
    CFRelease(info);
    return battery;
}

static NSSound *voice;
void depet_stop_sound(void) {
    [voice stop];
    voice = nil;
}

bool depet_play_sound(const uint8_t *wav, size_t size) {
    voice = [[NSSound alloc] initWithData:[NSData dataWithBytes:wav length:size]];
    return [voice play];
}

int depet_login_status(void) {
    if (@available(macOS 13.0, *)) {
        if (![NSBundle.mainBundle.bundlePath.pathExtension isEqualToString:@"app"]) return -1;
        switch (SMAppService.mainAppService.status) {
            case SMAppServiceStatusEnabled: return 1;
            case SMAppServiceStatusNotRegistered: return 0;
            case SMAppServiceStatusRequiresApproval: return 2;
            case SMAppServiceStatusNotFound: return 3;
        }
    }
    return -1;
}

void depet_login_settings(void) {
    if (@available(macOS 13.0, *)) [SMAppService openSystemSettingsLoginItems];
}

bool depet_login_set(bool enabled) {
    if (@available(macOS 13.0, *)) {
        SMAppService *service = SMAppService.mainAppService;
        return enabled ? [service registerAndReturnError:nil] : [service unregisterAndReturnError:nil];
    }
    return false;
}

void depet_preferences(void *view) {
    NSWindow *window = [(__bridge NSView *)view window];
    dispatch_async(dispatch_get_main_queue(), ^{
        if (window.miniaturized) [window deminiaturize:nil];
        [NSApp activateIgnoringOtherApps:YES];
        [window makeKeyAndOrderFront:nil];
    });
}

// Event codes shared with native.rs. Only the GPUI main thread may own or
// invoke this bridge. Never enter a GPUI update from an AppKit callback.
typedef void (*PetInput)(void *, int, int, int);
@interface DePetPanel : NSObject
@property(weak) NSPanel *window;
@property void *owner;
@property PetInput input;
@property NSStatusItem *status;
@property NSMenu *menu;
@property id localMonitor, motionMonitor;
@property NSMutableData *mask;
@property NSUInteger maskSide;
@property BOOL yarn, visible, pass, held, scheduled, topmost;
@property CGFloat opacity;
@property NSRect placement;
@property EventHotKeyRef shortcut;
@property EventHandlerRef handler;
@end

static OSStatus hotkey(EventHandlerCallRef __unused next, EventRef event, void *context) {
    EventHotKeyID key;
    if (GetEventParameter(event, kEventParamDirectObject, typeEventHotKeyID, NULL,
                          sizeof(key), NULL, &key) != noErr || key.signature != 'DPet')
        return eventNotHandledErr;
    DePetPanel *panel = (__bridge DePetPanel *)context;
    if (panel.owner) panel.input(panel.owner, 3, 0, 0);
    return noErr;
}

@implementation DePetPanel
- (void)command:(NSMenuItem *)item {
    if (_owner) _input(_owner, (int)item.tag, 0, 0);
}

- (NSMenuItem *)add:(NSString *)title tag:(NSInteger)tag to:(NSMenu *)menu {
    NSMenuItem *item = [menu addItemWithTitle:title action:@selector(command:) keyEquivalent:@""];
    item.tag = tag;
    item.target = self;
    return item;
}

- (void)installMenu {
    _status = [NSStatusBar.systemStatusBar statusItemWithLength:NSSquareStatusItemLength];
    NSImage *icon = [NSImage imageWithSystemSymbolName:@"cat.fill" accessibilityDescription:@"DePet"];
    if (!icon) icon = [NSImage imageWithSystemSymbolName:@"pawprint.fill" accessibilityDescription:@"DePet"];
    if (icon) _status.button.image = icon;
    else _status.button.title = @"猫";
    _status.button.toolTip = @"DePet";
    _menu = [[NSMenu alloc] initWithTitle:@"DePet"];
    _menu.autoenablesItems = NO;
    [self add:@"摸摸它" tag:10 to:_menu];
    NSMenuItem *tricks = [self add:@"狗狗动作" tag:18 to:_menu];
    tricks.submenu = [[NSMenu alloc] initWithTitle:tricks.title];
    tricks.hidden = YES;
    [self add:@"睡一会儿" tag:11 to:_menu];
    [self add:@"打个滚" tag:12 to:_menu];
    [self add:@"抛毛线球" tag:13 to:_menu];
    [self add:@"转一圈" tag:16 to:_menu];
    [_menu addItem:NSMenuItem.separatorItem];
    NSMenu *modes = [[NSMenu alloc] initWithTitle:@"活动模式"];
    NSInteger tag = 100;
    for (NSString *title in @[@"自由", @"跟随", @"陪伴", @"勿扰"]) {
        [self add:title tag:tag++ to:modes];
    }
    [modes addItem:NSMenuItem.separatorItem];
    [self add:@"勿扰 15 分钟" tag:115 to:modes];
    [self add:@"勿扰 30 分钟" tag:130 to:modes];
    [self add:@"勿扰 1 小时" tag:160 to:modes];
    [self add:@"活动模式" tag:17 to:_menu].submenu = modes;
    [self add:@"互动音效" tag:14 to:_menu];
    [self add:@"偏好设置…" tag:15 to:_menu];
    [_menu addItem:NSMenuItem.separatorItem];
    [self add:@"隐藏桌宠" tag:1 to:_menu];
    [self add:@"鼠标穿透" tag:2 to:_menu];
    [self add:@"召回到当前屏幕" tag:3 to:_menu];
    [_menu addItem:NSMenuItem.separatorItem];
    [self add:@"退出 DePet" tag:4 to:_menu];
    _status.menu = _menu;
}

- (void)workspace:(NSNotification *)note {
    if (!_owner) return;
    NSNotificationName name = note.name;
    if ([name isEqual:NSWorkspaceSessionDidResignActiveNotification]) _input(_owner, 30, 0, 0);
    if ([name isEqual:NSWorkspaceSessionDidBecomeActiveNotification]) _input(_owner, 31, 0, 0);
    if ([name isEqual:NSWorkspaceWillSleepNotification]) _input(_owner, 32, 0, 0);
    if ([name isEqual:NSWorkspaceDidWakeNotification]) _input(_owner, 33, 0, 0);
}

- (void)updateHit:(BOOL)motion {
    NSPanel *window = _window;
    if (!_owner || !window) return;
    if (!_visible || _pass) {
        if (!window.ignoresMouseEvents) window.ignoresMouseEvents = YES;
        return;
    }
    // A menu, a Space change or a system gesture can consume mouse-up.
    if (_held && motion && !(NSEvent.pressedMouseButtons & 1)) {
        _held = NO;
        int32_t cursor[2];
        depet_cursor(cursor);
        _input(_owner, 23, cursor[0], cursor[1]);
    }
    BOOL hit = _held;
    NSPoint mouse = NSEvent.mouseLocation;
    NSRect frame = window.frame;
    if (!hit && _maskSide && NSPointInRect(mouse, frame)) {
        NSUInteger x = floor((mouse.x - NSMinX(frame)) * _maskSide / frame.size.width);
        NSUInteger y = floor((NSMaxY(frame) - mouse.y) * _maskSide / frame.size.height);
        if (x < _maskSide && y < _maskSide)
            hit = ((const uint8_t *)_mask.bytes)[y*_maskSide+x] != 0;
    }
    if (window.ignoresMouseEvents == hit) window.ignoresMouseEvents = !hit;
    if (motion && hit && !_held && !_yarn)
        _input(_owner, 24, floor(mouse.x), floor(desktopTop() - mouse.y));
}

- (NSEvent *)handle:(NSEvent *)event {
    if (!_owner) return event;
    if (event.type == NSEventTypeMouseMoved) {
        [self updateHit:YES];
        return event;
    }
    if (event.window != _window || !_visible || _pass) return event;
    NSPoint p = [event.window convertPointToScreen:event.locationInWindow];
    int x = floor(p.x), y = floor(desktopTop()-p.y);
    if (event.type == NSEventTypeRightMouseDown ||
        (event.type == NSEventTypeLeftMouseDown && (event.modifierFlags & NSEventModifierFlagControl))) {
        if (_yarn) _input(_owner, 13, 0, 0);
        else [NSMenu popUpContextMenu:_menu withEvent:event forView:_window.contentView];
        return nil;
    }
    switch (event.type) {
        case NSEventTypeLeftMouseDown:
            _held = YES;
            _input(_owner, (event.modifierFlags & NSEventModifierFlagShift) ? 21 : 20, x, y);
            break;
        case NSEventTypeLeftMouseDragged:
            if (_held) _input(_owner, 22, x, y);
            break;
        case NSEventTypeLeftMouseUp:
            if (_held) _input(_owner, event.clickCount == 2 ? 25 : 23, x, y);
            _held = NO;
            [self updateHit:NO];
            break;
        default: break;
    }
    return nil;
}

- (void)install {
    NSPanel *window = _window;
    window.styleMask = NSWindowStyleMaskBorderless | NSWindowStyleMaskNonactivatingPanel;
    window.hidesOnDeactivate = NO;
    window.becomesKeyOnlyIfNeeded = YES;
    window.opaque = NO;
    window.backgroundColor = NSColor.clearColor;
    window.hasShadow = NO;
    window.ignoresMouseEvents = YES;
    window.animationBehavior = NSWindowAnimationBehaviorNone;
    window.collectionBehavior = NSWindowCollectionBehaviorCanJoinAllSpaces |
        NSWindowCollectionBehaviorFullScreenAuxiliary | NSWindowCollectionBehaviorIgnoresCycle;
    _mask = [NSMutableData data];
    __weak DePetPanel *weakSelf = self;
    NSEventMask events = NSEventMaskLeftMouseDown | NSEventMaskLeftMouseDragged |
        NSEventMaskLeftMouseUp | NSEventMaskRightMouseDown | NSEventMaskRightMouseUp | NSEventMaskMouseMoved;
    _localMonitor = [NSEvent addLocalMonitorForEventsMatchingMask:events handler:^NSEvent *(NSEvent *e) {
        DePetPanel *panel = weakSelf;
        return panel ? [panel handle:e] : e;
    }];
    // A click-through window gets no local movement events until the pointer
    // reaches an opaque pixel. Observe movement only, never keys or clicks.
    _motionMonitor = [NSEvent addGlobalMonitorForEventsMatchingMask:NSEventMaskMouseMoved handler:^(NSEvent *__unused e) {
        [weakSelf updateHit:YES];
    }];
    if (!_yarn) {
        [self installMenu];
        for (NSString *name in @[NSWorkspaceSessionDidResignActiveNotification,
                                 NSWorkspaceSessionDidBecomeActiveNotification,
                                 NSWorkspaceWillSleepNotification, NSWorkspaceDidWakeNotification]) {
            [NSWorkspace.sharedWorkspace.notificationCenter addObserver:self
                selector:@selector(workspace:) name:name object:nil];
        }
    }
}

// Moving a window can synchronously invoke GPUI's resize callback. Coalesce
// moves and style changes after the current GPUI borrow ends.
- (void)schedule {
    if (_scheduled) return;
    _scheduled = YES;
    dispatch_async(dispatch_get_main_queue(), ^{
        self.scheduled = NO;
        NSPanel *window = self.window;
        if (!self.owner || !window) return;
        NSRect frame = self.placement;
        frame.origin.y = desktopTop() - NSMaxY(frame);
        if (!NSEqualRects(frame, window.frame)) [window setFrame:frame display:NO];
        NSInteger level = self.topmost ? NSFloatingWindowLevel : NSNormalWindowLevel;
        if (window.level != level) window.level = level;
        if (window.alphaValue != self.opacity) window.alphaValue = self.opacity;
        if (self.visible && !window.visible) [window orderFrontRegardless];
        if (!self.visible && window.visible) [window orderOut:nil];
        [self updateHit:NO];
    });
}
@end

void *depet_install(void *view, bool yarn, PetInput input, void *owner) {
    DePetPanel *panel = [DePetPanel new];
    panel.window = (NSPanel *)[(__bridge NSView *)view window];
    panel.yarn = yarn;
    panel.input = input;
    panel.owner = owner;
    [panel install];
    return (__bridge_retained void *)panel;
}

void depet_remove(void *context) {
    DePetPanel *panel = (__bridge_transfer DePetPanel *)context;
    panel.owner = NULL;
    if (panel.localMonitor) [NSEvent removeMonitor:panel.localMonitor];
    if (panel.motionMonitor) [NSEvent removeMonitor:panel.motionMonitor];
    if (panel.status) [NSStatusBar.systemStatusBar removeStatusItem:panel.status];
    [NSWorkspace.sharedWorkspace.notificationCenter removeObserver:panel];
    if (panel.shortcut) UnregisterEventHotKey(panel.shortcut);
    if (panel.handler) RemoveEventHandler(panel.handler);
}

bool depet_hotkey(void *context, bool enabled) {
    DePetPanel *panel = (__bridge DePetPanel *)context;
    if (!enabled) {
        if (panel.shortcut) UnregisterEventHotKey(panel.shortcut);
        panel.shortcut = NULL;
        return true;
    }
    if (!panel.handler) {
        EventTypeSpec spec = {kEventClassKeyboard, kEventHotKeyPressed};
        EventHandlerRef handler = NULL;
        if (InstallApplicationEventHandler(hotkey, 1, &spec, context, &handler) != noErr) return false;
        panel.handler = handler;
    }
    EventHotKeyRef shortcut = NULL;
    if (RegisterEventHotKey(kVK_ANSI_D, controlKey | optionKey | shiftKey, (EventHotKeyID){'DPet', 1},
                            GetApplicationEventTarget(), 0, &shortcut) != noErr) return false;
    panel.shortcut = shortcut;
    return true;
}

void depet_panel(void *context, int x, int y, int side, bool visible, bool pass, bool topmost, uint8_t opacity) {
    DePetPanel *panel = (__bridge DePetPanel *)context;
    panel.placement = NSMakeRect(x, y, side, side);
    panel.visible = visible;
    panel.pass = pass;
    if (!visible || pass) panel.held = NO;
    panel.topmost = topmost;
    panel.opacity = opacity/100.;
    [panel schedule];
}

void depet_add_trick(void *context, int tag, const char *title) {
    DePetPanel *panel = (__bridge DePetPanel *)context;
    [panel add:[NSString stringWithUTF8String:title] tag:tag to:[panel.menu itemWithTag:18].submenu];
}

void depet_menu(void *context, int mode, bool asleep, bool yarn, bool audio, bool manual, bool visible, bool canine) {
    NSMenu *menu = [(__bridge DePetPanel *)context menu];
    [menu itemWithTag:1].title = visible ? @"隐藏桌宠" : @"显示桌宠";
    [menu itemWithTag:2].title = manual ? @"恢复交互" : @"鼠标穿透";
    [menu itemWithTag:11].title = asleep ? @"叫醒它" : @"睡一会儿";
    [menu itemWithTag:13].title = yarn ? @"收起毛线球" : @"抛毛线球";
    [menu itemWithTag:14].state = audio;
    [menu itemWithTag:18].hidden = !canine;
    [menu itemWithTag:18].enabled = visible && mode != 3;
    for (int i=0; i<4; ++i) [[menu itemWithTag:17].submenu itemWithTag:100+i].state = mode == i;
    for (int i=10; i<=16; ++i) if (i != 15) [menu itemWithTag:i].enabled = visible && mode != 3;
}

void depet_mask(void *context, const uint8_t *pixels, size_t side, const size_t *bounds) {
    DePetPanel *panel = (__bridge DePetPanel *)context;
    panel.maskSide = side;
    panel.mask.length = side*side;
    uint8_t *mask = panel.mask.mutableBytes;
    memset(mask, 0, side*side);
    for (size_t y = bounds[1]; y < bounds[3]; ++y) {
        for (size_t x = bounds[0]; x < bounds[2]; ++x) {
            size_t index = y*side+x;
            const uint8_t *p = pixels + 4*index;
            mask[index] = p[3] && (p[0] || p[1] || p[2]);
        }
    }
    [panel updateHit:NO];
}
