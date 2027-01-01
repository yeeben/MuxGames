// The app is written in Rust. This only hands over to it.

#import <Foundation/Foundation.h>

extern void motion_arcade_main(void);

int main(int argc, char *argv[]) {
    @autoreleasepool {
        motion_arcade_main();
    }
    return 0;
}
