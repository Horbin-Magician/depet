#import <AppKit/AppKit.h>

static void label(NSString *text, CGFloat size, CGFloat x, CGFloat y, CGFloat alpha, bool outline) {
    NSDictionary *style = @{
        NSFontAttributeName: [NSFont boldSystemFontOfSize:size],
        NSForegroundColorAttributeName: [NSColor colorWithWhite:.1 alpha:alpha],
        NSStrokeColorAttributeName: [NSColor colorWithWhite:.98 alpha:alpha],
        NSStrokeWidthAttributeName: @(outline ? -9 : 0)
    };
    NSSize s = [text sizeWithAttributes:style];
    [text drawAtPoint:NSMakePoint(x - s.width/2, y - s.height/2) withAttributes:style];
}

static void oval(CGContextRef g, CGFloat x, CGFloat y, CGFloat w, CGFloat h, CGFloat width) {
    CGContextSetGrayFillColor(g, 1, 1);
    CGContextSetGrayStrokeColor(g, .04, 1);
    CGContextSetLineWidth(g, width);
    CGContextAddEllipseInRect(g, CGRectMake(x - w/2, y - h/2, w, h));
    CGContextDrawPath(g, kCGPathFillStroke);
}

static void bubble(CGContextRef g, NSString *text, CGFloat x, CGFloat y, CGFloat heading,
                   bool notice, CGFloat t) {
    CGFloat size = notice ? 17 : 23;
    CGFloat w = [text sizeWithAttributes:@{NSFontAttributeName: [NSFont boldSystemFontOfSize:size]}].width + 30;
    w = MIN(212, MAX(notice ? 90 : 60, w));
    CGFloat sign = cos(heading) > .2 ? 1 : -1;
    CGFloat center = MIN(230-w/2, MAX(10+w/2, x + (notice ? 0 : sign*26)));
    CGFloat alpha = notice ? t : MIN(1, MAX(0, (1.1-t)/.22));
    CGContextTranslateCTM(g, center, MIN(201, y+26) - (1-alpha)*5);
    CGContextSetAlpha(g, alpha);
    if (notice) {
        oval(g, MIN(26, MAX(-26, x-center)), -24, 8, 7, 1.7);
    } else {
        CGFloat pop = MIN(1, t/.13);
        if (pop <= .05) return;
        CGContextScaleCTM(g, pop, pop);
        oval(g, -sign*14, -24, 8.4, 7.1, 2);
        oval(g, -sign*18, -32, 5.2, 4.4, 2);
        CGContextRotateCTM(g, sin(t*18)*.02+.02);
    }
    oval(g, 0, 0, w, notice ? 38 : 34, notice ? 2.1 : 3);
    label(text, size, 0, 0, 1, false);
}

static void affection(CGContextRef g, CGFloat x, CGFloat y, CGFloat t, bool dog) {
    for (int i=0; i<4; ++i) {
        CGFloat k = t/1.5 - i*.16;
        if (k <= 0 || k >= 1) continue;
        CGFloat r = 5.5 + (i%3)*1.6;
        CGContextSaveGState(g);
        CGContextTranslateCTM(g, x + (i%2 ? -1 : 1)*(17+i*4) + sin(k*8)*2, y-8+34*k);
        CGContextScaleCTM(g, r, r);
        CGContextSetGrayStrokeColor(g, .98, 1-k*k);
        if (dog) CGContextSetRGBFillColor(g, 1., .506, .565, 1-k*k);
        else CGContextSetRGBFillColor(g, .90, .71, .22, 1-k*k);
        CGContextSetLineWidth(g, 2.4/r);
        CGContextMoveToPoint(g, 0, -.9);
        CGContextAddCurveToPoint(g, -1.5, .1, -.8, 1.25, 0, .5);
        CGContextAddCurveToPoint(g, .8, 1.25, 1.5, .1, 0, -.9);
        CGContextClosePath(g);
        CGContextDrawPath(g, kCGPathFillStroke);
        CGContextRestoreGState(g);
    }
    if (dog) return;
    for (int sign=-1; sign<=1; sign+=2) {
        for (int i=0; i<2; ++i) {
            CGFloat a = 120 + sign*(46+i*5+sin(t*45)), b = a+sign*10./3.;
            CGContextSetGrayStrokeColor(g, .45, i ? .35 : .75);
            CGContextSetLineWidth(g, 1.6);
            CGContextMoveToPoint(g, a, 82);
            CGContextAddCurveToPoint(g, b, 89.3, b, 96.7, a, 104);
            CGContextStrokePath(g);
        }
    }
}

static void tap(CGContextRef g, CGFloat x, CGFloat y, CGFloat heading, CGFloat t) {
    CGFloat k = (t-.09)/.3, inner = 9+7*k, outer = inner+7*(1-.6*k);
    CGFloat way = atan2(sin(heading)*.42, cos(heading));
    for (int i=-2; i<=2; ++i) {
        CGFloat dx = cos(way+i*.5), dy = sin(way+i*.5)*.75;
        for (int layer=0; layer<2; ++layer) {
            CGContextSetLineWidth(g, layer ? 1.7 : 4.1);
            CGContextSetGrayStrokeColor(g, layer ? .1 : .98, 1-k);
            CGContextMoveToPoint(g, x+dx*inner, y+dy*inner);
            CGContextAddLineToPoint(g, x+dx*outer, y+dy*outer);
            CGContextStrokePath(g);
        }
    }
}

typedef struct { float path[8], alpha; } DePetStroke;

static void motionLines(CGContextRef g, const DePetStroke *lines) {
    for (int i=0; i<4; ++i) {
        const float *v = lines[i].path;
        CGFloat alpha = lines[i].alpha;
        if (alpha <= .01) continue;
        for (int layer=0; layer<2; ++layer) {
            CGContextSetLineWidth(g, layer ? 1.4 : 3.6);
            if (layer) CGContextSetRGBStrokeColor(g, .392, .349, .4, alpha);
            else CGContextSetGrayStrokeColor(g, .98, alpha);
            CGContextMoveToPoint(g, v[0], v[1]);
            CGContextAddCurveToPoint(g, v[2], v[3], v[4], v[5], v[6], v[7]);
            CGContextStrokePath(g);
        }
    }
}

bool depet_effect(uint8_t *pixels, uint32_t side, const float *p, int kind, float t, const char *labelText, const DePetStroke *strokes) {
    @autoreleasepool {
        CGColorSpaceRef space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
        CGContextRef g = CGBitmapContextCreate(pixels, side, side, 8, side*4, space,
            kCGImageAlphaPremultipliedFirst | kCGBitmapByteOrder32Little);
        CGColorSpaceRelease(space);
        if (!g) return false;
        [NSGraphicsContext saveGraphicsState];
        NSGraphicsContext.currentContext = [NSGraphicsContext graphicsContextWithCGContext:g flipped:NO];
        CGContextScaleCTM(g, p[0], p[0]);
        CGContextTranslateCTM(g, -p[1], -p[2]);
        CGContextSetLineCap(g, kCGLineCapRound);
        CGContextSetLineJoin(g, kCGLineJoinRound);
        NSString *text = @(labelText);
        switch (kind) {
            case 0: case 1: bubble(g, text, p[3], p[4], p[7], kind==0, t); break;
            case 2:
                for (int i=0; i<3; ++i) {
                    CGFloat k = fmod((t-1.2)/2.7 + i/3., 1.);
                    label(text, 9+9*k, p[3]+12+17*k+sin(k*7)*2, p[4]+2+36*k, MIN(1,k*6)*(1-k), true);
                }
                break;
            case 3: case 5: affection(g, p[3], p[4], t, kind==5); break;
            case 4: tap(g, p[5], p[6], p[7], t); break;
            case 6: motionLines(g, strokes); break;
        }
        [NSGraphicsContext restoreGraphicsState];
        CGContextRelease(g);
        return true;
    }
}
