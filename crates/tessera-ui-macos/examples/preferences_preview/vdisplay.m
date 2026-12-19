// Dev tool, not built by cargo. build: clang -fobjc-arc -framework Foundation -framework CoreGraphics vdisplay.m -o /tmp/vdisplay/vdisplay
// Creates one virtual display for the life of this process (hotplug test double).
// usage: vdisplay <width> <height> [seconds]   (portrait = height > width). Exits, and the display disappears.
#import <Foundation/Foundation.h>
#import <CoreGraphics/CoreGraphics.h>

@interface CGVirtualDisplayMode : NSObject
- (instancetype)initWithWidth:(NSUInteger)w height:(NSUInteger)h refreshRate:(double)r;
@end
@interface CGVirtualDisplaySettings : NSObject
@property(retain) NSArray *modes;
@property NSUInteger hiDPI;
@end
@interface CGVirtualDisplayDescriptor : NSObject
@property(retain) NSString *name;
@property NSUInteger maxPixelsWide, maxPixelsHigh;
@property CGSize sizeInMillimeters;
@property NSUInteger productID, vendorID, serialNum;
@property(retain) dispatch_queue_t queue;
@end
@interface CGVirtualDisplay : NSObject
- (instancetype)initWithDescriptor:(CGVirtualDisplayDescriptor *)d;
- (BOOL)applySettings:(CGVirtualDisplaySettings *)s;
@property(readonly) CGDirectDisplayID displayID;
@end

int main(int argc, char **argv) {
  @autoreleasepool {
    NSUInteger w = argc > 1 ? atoi(argv[1]) : 1920, h = argc > 2 ? atoi(argv[2]) : 1080;
    int secs = argc > 3 ? atoi(argv[3]) : 60;
    CGVirtualDisplayDescriptor *d = [CGVirtualDisplayDescriptor new];
    d.name = @"Tessera Test Display";
    d.maxPixelsWide = w; d.maxPixelsHigh = h;
    d.sizeInMillimeters = CGSizeMake(w * 0.25, h * 0.25);
    d.productID = 0x7e55; d.vendorID = 0x7e55; d.serialNum = (NSUInteger)(w * 10000 + h);
    d.queue = dispatch_get_main_queue();
    CGVirtualDisplay *v = [[CGVirtualDisplay alloc] initWithDescriptor:d];
    if (!v) { fprintf(stderr, "no virtual display\n"); return 2; }
    CGVirtualDisplaySettings *s = [CGVirtualDisplaySettings new];
    s.hiDPI = 0;
    s.modes = @[ [[CGVirtualDisplayMode alloc] initWithWidth:w height:h refreshRate:60] ];
    if (![v applySettings:s]) { fprintf(stderr, "applySettings failed\n"); return 3; }
    printf("display %u %lux%lu\n", v.displayID, (unsigned long)w, (unsigned long)h);
    fflush(stdout);
    [[NSRunLoop currentRunLoop] runUntilDate:[NSDate dateWithTimeIntervalSinceNow:secs]];
  }
  return 0;
}
