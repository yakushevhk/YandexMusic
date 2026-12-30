// Objective-C shim for MediaPlayer: exposes the localized now-playing keys as
// plain C pointers and builds MPMediaItemArtwork from a cached cover file.
#import <Cocoa/Cocoa.h>
#import <MediaPlayer/MediaPlayer.h>

const void *np_key_title(void) { return (__bridge const void *)MPMediaItemPropertyTitle; }
const void *np_key_artist(void) { return (__bridge const void *)MPMediaItemPropertyArtist; }
const void *np_key_album(void) { return (__bridge const void *)MPMediaItemPropertyAlbumTitle; }
const void *np_key_duration(void) { return (__bridge const void *)MPMediaItemPropertyPlaybackDuration; }
const void *np_key_artwork(void) { return (__bridge const void *)MPMediaItemPropertyArtwork; }
const void *np_key_elapsed(void) { return (__bridge const void *)MPNowPlayingInfoPropertyElapsedPlaybackTime; }
const void *np_key_rate(void) { return (__bridge const void *)MPNowPlayingInfoPropertyPlaybackRate; }
const void *np_key_default_rate(void) { return (__bridge const void *)MPNowPlayingInfoPropertyDefaultPlaybackRate; }

// Returns a +1 retained MPMediaItemArtwork (caller releases with objc_release).
void *np_make_artwork(const char *path) {
    @autoreleasepool {
        if (!path) return NULL;
        NSString *p = [NSString stringWithUTF8String:path];
        if (!p) return NULL;
        NSImage *img = [[NSImage alloc] initWithContentsOfFile:p];
        if (!img) return NULL;
        NSSize sz = img.size;
        if (sz.width <= 0 || sz.height <= 0) sz = NSMakeSize(400, 400);
        MPMediaItemArtwork *art = [[MPMediaItemArtwork alloc] initWithBoundsSize:sz
                                                                requestHandler:^NSImage *(CGSize size) {
            (void)size;
            return img;
        }];
        return (__bridge_retained void *)art;
    }
}
