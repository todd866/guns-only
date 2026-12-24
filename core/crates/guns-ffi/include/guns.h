// Guns Only: what a Swift app and the game say to each other.
//
// The app owns the window, the display's clock and the controllers. The game owns everything else:
// flight, camera, drawing, and what each button means. The app reports which physical control moved
// and never decides what it does.
//
// Every call is made on the main thread, except the log, which may come from any, and guns_sound_render,
// which belongs to the audio thread.
//
// tests/header.rs compiles this file and compares it with the Rust side.

#ifndef GUNS_H
#define GUNS_H

#include <stdint.h>

// Raised whenever a struct or the meaning of a field changes. guns_create refuses a mismatch.
#define GUNS_VERSION 2u

typedef struct GunsEngine GunsEngine;

// GunsInput.device: what kind of thing it is.
#define GUNS_DEVICE_NONE 0u
#define GUNS_DEVICE_PAD 1u
#define GUNS_DEVICE_REMOTE 2u
#define GUNS_DEVICE_KEYBOARD 3u

// GunsInput.buttons and .pressed, named for the place on a controller. On the Siri Remote the four
// directions are its ring, MENU is Back, and CLICK is the pad pressed in the middle, or anywhere on a
// remote that has no ring.
#define GUNS_BUTTON_A (1u << 0)
#define GUNS_BUTTON_B (1u << 1)
#define GUNS_BUTTON_X (1u << 2)
#define GUNS_BUTTON_Y (1u << 3)
#define GUNS_BUTTON_LB (1u << 4)
#define GUNS_BUTTON_RB (1u << 5)
#define GUNS_BUTTON_L3 (1u << 6)
#define GUNS_BUTTON_R3 (1u << 7)
#define GUNS_BUTTON_UP (1u << 8)
#define GUNS_BUTTON_DOWN (1u << 9)
#define GUNS_BUTTON_LEFT (1u << 10)
#define GUNS_BUTTON_RIGHT (1u << 11)
#define GUNS_BUTTON_MENU (1u << 12)
#define GUNS_BUTTON_OPTIONS (1u << 13)
#define GUNS_BUTTON_CLICK (1u << 14)
#define GUNS_BUTTON_PLAY_PAUSE (1u << 15)

// GunsInput.keys and .keys_pressed, named for what is printed on an American keyboard.
#define GUNS_KEY_UP (1u << 0)
#define GUNS_KEY_DOWN (1u << 1)
#define GUNS_KEY_LEFT (1u << 2)
#define GUNS_KEY_RIGHT (1u << 3)
#define GUNS_KEY_A (1u << 4)
#define GUNS_KEY_D (1u << 5)
#define GUNS_KEY_W (1u << 6)
#define GUNS_KEY_S (1u << 7)
#define GUNS_KEY_SPACE (1u << 8)
#define GUNS_KEY_G (1u << 9)
#define GUNS_KEY_H (1u << 10)
#define GUNS_KEY_R (1u << 11)
#define GUNS_KEY_T (1u << 12)
#define GUNS_KEY_C (1u << 13)
#define GUNS_KEY_P (1u << 14)
#define GUNS_KEY_I (1u << 15)
#define GUNS_KEY_J (1u << 16)
#define GUNS_KEY_K (1u << 17)
#define GUNS_KEY_L (1u << 18)
#define GUNS_KEY_ENTER (1u << 19)
#define GUNS_KEY_ESCAPE (1u << 20)
#define GUNS_KEY_X (1u << 21)
#define GUNS_KEY_TAB (1u << 22)

typedef struct GunsInput {
    uint32_t device;
    uint32_t buttons; // held now
    uint32_t pressed; // went down since the last frame, even if already up again
    uint32_t keys;
    uint32_t keys_pressed;
    // Sticks: -1..1, right and up positive. Triggers: 0..1.
    float left_x, left_y, right_x, right_y;
    float left_trigger, right_trigger;
    // Thumb on the Siri Remote: -1..1 from the middle of the pad, right and up positive.
    float touch_x, touch_y;
    uint32_t touching; // 1 while a thumb rests on the pad
    uint32_t pads;     // controllers connected
} GunsInput;

// The most that can be reported at once.
#define GUNS_MODEL_UNSURE (1u << 31)
#define GUNS_HANDS 8u

// One thing that somebody holds. The app gives each a number when it first sees it and never uses a number
// twice. The game decides who it belongs to.
typedef struct GunsHeld {
    uint32_t id;
    uint32_t model; // the same for two of one kind, so that one that comes back is known again; 0 if unknown.
                    // With the top bit set nobody can say what is printed on its buttons
    GunsInput input;
} GunsHeld;

// GunsConfig.flags
#define GUNS_START_DEMO (1u << 0) // fly by itself, for pictures and for checking a machine
#define GUNS_START_MAC (1u << 1)  // draw for a recent Mac rather than an Apple TV
#define GUNS_START_PICTURES (1u << 3) // the app can put a photograph where the player will find it
#define GUNS_START_METALFX (1u << 2) // enlarge with MetalFX, where there is one, in place of our own way

// Level: 1 error, 2 warning, 3 information. The text is UTF-8, len bytes, with no zero at its end.
typedef void (*GunsLog)(uint32_t level, const char *text, uint32_t len);

typedef struct GunsConfig {
    uint32_t version; // GUNS_VERSION
    uint32_t flags;
    void *layer; // CAMetalLayer *; the game keeps its own reference
    uint32_t width, height; // of the drawable, in pixels
    GunsLog log; // may be null
    const uint8_t *saved; // what guns_saved last gave, or null
    const char *assets;   // the folder of files the game is made of, as UTF-8
    uint32_t saved_len;
    uint32_t reserved;
} GunsConfig;

// Null on failure, after saying why through the log.
GunsEngine *guns_create(const GunsConfig *config);
void guns_destroy(GunsEngine *engine);

typedef struct GunsFrame {
    double shown_at; // seconds from any start: when this picture will reach the display
    uint32_t width, height;
    GunsHeld held[GUNS_HANDS]; // only what is connected now
    uint32_t count;
    uint32_t reserved;
} GunsFrame;

// GunsFeedback.flags
#define GUNS_FEEDBACK_SYSTEM_BACK (1u << 0) // top level: let the system have the Back button
#define GUNS_FEEDBACK_KEEP_AWAKE (1u << 1)  // hold off the screen saver
#define GUNS_FEEDBACK_TIMING (1u << 2)      // the timing display is up
#define GUNS_FEEDBACK_SAVE (1u << 3)        // call guns_saved and keep what it gives
#define GUNS_FEEDBACK_PICTURE (1u << 5)     // the player wants a photograph kept: call guns_picture
#define GUNS_FEEDBACK_QUIET (1u << 4)       // paused: nothing to hear but the menu

typedef struct GunsHand {
    uint32_t player; // 1 to 4, for the controller's lamp, or 0 when it is nobody's
    float rumble_low, rumble_high; // 0..1, the heavy and the light motor
} GunsHand;

typedef struct GunsFeedback {
    uint32_t flags;
    GunsHand hands[GUNS_HANDS]; // in the order of GunsFrame.held
} GunsFeedback;

// Moves the game on to shown_at and draws it. 1 if a picture was shown, 0 if the display had nothing
// to draw on, negative if the graphics card is gone.
int32_t guns_frame(GunsEngine *engine, const GunsFrame *frame, GunsFeedback *feedback);

// The app is leaving the screen: pause, draw that once, and leave the graphics card idle.
void guns_suspend(GunsEngine *engine);

// Copies the settings to keep into bytes and returns their length, or 0 if they do not fit.
uint32_t guns_saved(const GunsEngine *engine, uint8_t *bytes, uint32_t capacity);

// Points bytes at a PNG file and returns its length, or 0 when there is none. The file stays until
// guns_picture_kept says what became of it: 1 kept, 0 lost.
uint32_t guns_picture(const GunsEngine *engine, const uint8_t **bytes);
void guns_picture_kept(GunsEngine *engine, uint32_t kept);
typedef struct GunsSound GunsSound;

// The sound of the game, for something that plays rate samples a second. It follows guns_frame and
// guns_suspend by itself, and may outlive the engine.
GunsSound *guns_sound_create(const GunsEngine *engine, double rate);

// The next frames samples, -1..1, for each side. Never waits and never asks for memory. For one thread at
// a time.
void guns_sound_render(GunsSound *sound, float *left, float *right, uint32_t frames);

// Only once nothing calls guns_sound_render any more.
void guns_sound_destroy(GunsSound *sound);

#endif
