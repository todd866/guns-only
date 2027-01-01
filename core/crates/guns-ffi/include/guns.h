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
#define GUNS_VERSION 3u

typedef struct GunsEngine GunsEngine;

// GunsInput.device: what kind of thing it is.
#define GUNS_DEVICE_NONE 0u
#define GUNS_DEVICE_PAD 1u
#define GUNS_DEVICE_REMOTE 2u
#define GUNS_DEVICE_KEYBOARD 3u
#define GUNS_DEVICE_TOUCH 4u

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
#define GUNS_KEY_SHIFT (1u << 23)
#define GUNS_KEY_ONE (1u << 24)
#define GUNS_KEY_TWO (1u << 25)
#define GUNS_KEY_THREE (1u << 26)
#define GUNS_KEY_B (1u << 27)
#define GUNS_KEY_DIM (1u << 28)
#define GUNS_KEY_BRIGHTEN (1u << 29)
#define GUNS_KEY_V (1u << 30)
#define GUNS_KEY_Z (1u << 31)

typedef struct GunsInput {
    uint32_t device;
    uint32_t buttons; // held now
    uint32_t pressed; // went down since the last frame, even if already up again
    uint32_t keys;
    uint32_t keys_pressed;
    // Sticks: -1..1, right and up positive. Triggers: 0..1.
    float left_x, left_y, right_x, right_y;
    float left_trigger, right_trigger;
    // Thumb on the Siri Remote: -1..1 from the middle of the pad, right and up positive. On a phone the game
    // makes this for itself, from guns_touch.
    float touch_x, touch_y;
    uint32_t touching; // 1 while a thumb rests on the pad
    uint32_t pads;     // controllers connected
} GunsInput;

// The most that can be reported at once.
#define GUNS_MODEL_UNSURE (1u << 31)
#define GUNS_HANDS 8u

// One thing that somebody holds. The app gives each a number when it first sees it and never uses a number
// twice. The game decides who it belongs to. The glass of a phone is the game's to report, and is number 1.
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
#define GUNS_START_HANGAR (1u << 8) // times 1 to 4: the match in the hangar plays by itself in so many pictures, to time a machine
#define GUNS_START_SPACE (1u << 11) // fly the set path in space by itself, to time a machine
#define GUNS_START_MARINES (1u << 14) // shared tank trial from the base
#define GUNS_START_CITY (1u << 17) // downtown Anchorage, solo then split
#define GUNS_START_PASS (1u << 15) // snowy Hatcher Pass, solo then split
#define GUNS_START_PACIFIC (1u << 16) // Free Drive with the optional Pacific pack
#define GUNS_START_BASE (1u << 18) // on foot at the base, where the checks of two players begin
#define GUNS_START_WOODS (1u << 13) // Free Drive timing run at Bird Creek
#define GUNS_START_RALLY (1u << 12) // TV timing run with two scripted local drivers
#define GUNS_START_PHONE (1u << 4) // draw for a phone, and begin with its glass rather than a controller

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
uint32_t guns_link_trial(GunsEngine *engine, uint32_t host);
uint32_t guns_link_id(const GunsEngine *engine);
uint32_t guns_link_receive(GunsEngine *engine, uint32_t host, const uint8_t *data, uint32_t len);
uint32_t guns_link_packet(GunsEngine *engine, uint32_t host, double time, uint8_t *out); // 512 bytes

typedef struct GunsFrame {
    double shown_at; // seconds from any start: when this picture will reach the display
    uint32_t width, height;
    GunsHeld held[GUNS_HANDS]; // only what is connected now. On a phone, never the glass: the game has that.
    uint32_t count;
    uint32_t reconnected; // bit i: held[i] returned since the last picture, even if no picture missed it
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

// GunsFeedback.buttons, and what guns_controls returns: what a phone's page has under its thumbs. None without a
// phone, and none while a controller is in use: see guns_touch.
#define GUNS_BUTTONS_NONE 0u
#define GUNS_BUTTONS_SPEED 1u
#define GUNS_BUTTONS_POWER 2u
#define GUNS_BUTTONS_GO_AROUND 3u
#define GUNS_BUTTONS_HEIGHT 4u
#define GUNS_BUTTONS_LEVER 5u
#define GUNS_BUTTONS_TILTED 6u
#define GUNS_BUTTONS_TILTED_HELICOPTER 7u
#define GUNS_BUTTONS_FIGHT 8u

typedef struct GunsFeedback {
    uint32_t flags;
    uint32_t buttons;
    GunsHand hands[GUNS_HANDS]; // one for each of the frame's held, in its order
    uint32_t ids[GUNS_HANDS];   // and which each was, as the app numbers them: 0 for the glass of a phone
} GunsFeedback;

// Moves the game on to shown_at and draws it. 1 if a picture was shown, 0 if the display had nothing
// to draw on, negative if the graphics card is gone.
int32_t guns_frame(GunsEngine *engine, const GunsFrame *frame, GunsFeedback *feedback);

#ifdef __APPLE__
#include <TargetConditionals.h>
#if TARGET_OS_TV && TARGET_OS_SIMULATOR
// Read-only observations for the silent two-controller UI test. No device ABI changes.
typedef struct GunsCouchState {
    uint32_t panes, walking, invitation, race, tow, endSelected;
    double positions[6]; // x,y,z for each walker, car or pod, in metres
    uint32_t plannerOpen, snowGear[2]; // 0 away, 1 skis, 2 snowboard, 3 wing
    uint32_t helmetSeats; // bit 0 for the first rider, bit 1 for the second
    double downhill[2], canopy[2];
    uint32_t localMine, jet, secondCabin, kartSeats, firstCabin, rallySeats, tourerSeats, podControls;
    uint32_t kartTimes[2];
    double routeMetres[2]; // -1 when no route is active
    uint32_t truckSeats, rampCrew, rampCleared, rampMoving;
    uint32_t goldRun, goldHolds[2], goldBank;
    double goldRange;
    uint32_t kartStars;
    uint32_t lunarPhase;
    uint32_t lunarCores[2];
    double lunarAltitude;
    uint32_t tankWave, gunnerRecoil; // 0 outside the tank, then one-based objective and P2 shot pulse
} GunsCouchState;
void guns_couch_state(const GunsEngine *engine, GunsCouchState *state);
#endif
#endif

// Nonzero while tvOS reports serious or critical thermal pressure.
void guns_thermal_pressure(GunsEngine *engine, uint32_t hot);

// Native display period in seconds, independent of skipped frames.
void guns_display_period(GunsEngine *engine, double seconds);

// The app is leaving the screen: pause, let go of every finger, draw that once, and leave the graphics card idle.
void guns_suspend(GunsEngine *engine);

// Copies the settings to keep into bytes and returns their length, or 0 if they do not fit.
uint32_t guns_saved(const GunsEngine *engine, uint8_t *bytes, uint32_t capacity);

// Points bytes at a PNG file and returns its length, or 0 when there is none. The file stays until
// guns_picture_kept says what became of it: 1 kept, 0 lost.
uint32_t guns_picture(const GunsEngine *engine, const uint8_t **bytes);
void guns_picture_kept(GunsEngine *engine, uint32_t kept);

// ---- A phone. The app says what touches the glass and how the phone is held. The game says what its page
// has under its thumbs and where, as often as anything changes.

// GunsTouch.phase
#define GUNS_TOUCH_DOWN 1u
#define GUNS_TOUCH_MOVE 2u
#define GUNS_TOUCH_UP 3u
#define GUNS_TOUCH_LOST 4u // the system took the finger away, for a call or a gesture of its own: nothing comes of it

// GunsTouch.on: what a finger is on. The first is the picture itself. The rest are the page's own, where
// guns_controls puts them.
#define GUNS_ON_PICTURE 0u
#define GUNS_ON_FASTER 1u
#define GUNS_ON_SLOWER 2u
#define GUNS_ON_VIEW 3u
#define GUNS_ON_WHEELS 4u
#define GUNS_ON_CENTRE 5u
#define GUNS_ON_LEVER 6u
#define GUNS_ON_BRAKE 7u

typedef struct GunsTouch {
    uint32_t finger; // any number that stays with one finger while it is down, and is given to none other meanwhile
    uint32_t phase;  // GUNS_TOUCH_
    uint32_t on;     // GUNS_ON_
    float x, y;      // in points, from the left and the top of the glass
    double time;     // seconds on any clock: when it happened
} GunsTouch;

uint32_t guns_map_click(GunsEngine *engine, float x, float y);
// Local camera angles in radians. Nonzero reset forgets the sample and neutral position.
void guns_head_pose(GunsEngine *engine, double right, double up, uint32_t reset);
void guns_storm_wings(GunsEngine *engine);

// The glass of a phone: this many points across and down, and what the notch, the round corners and the home
// bar need at each edge: left, top, right, bottom. Before the first picture, and again when the phone turns over.
void guns_glass(GunsEngine *engine, float wide, float tall, float left, float top, float right, float bottom);

// Every finger that came down, moved or lifted since the last picture, as it happened. What a finger does is the
// game's to decide: on the picture the first one flies, the second looks round, and a tap is a press where it
// was; on its own controls, what guns_controls says they are for. Any touch puts the glass back in use, and the
// next controller that is used takes it away again.
void guns_touch(GunsEngine *engine, const GunsTouch *touches, uint32_t count);

typedef struct GunsControls {
    uint32_t buttons; // GUNS_BUTTONS_
    uint32_t reserved;
    const char *title; // round button caption or dogfight throttle setting. Zero-terminated UTF-8, good until guns_destroy.
    float slower[4];   // left, top, width and height, in points on the glass. A width of 0: it is not there.
    float faster[4];
    float view[4];     // while the phone steers by being tilted
    float wheels[4];   // In GUNS_BUTTONS_FIGHT this slot holds the separate GUNS_ON_BRAKE button.
    float centre[4];
    float lever[4];    // the lever, as a finger finds it
    float track[4];    // the line inside it that its handle moves along, from its bottom to its top
    float handle[4];   // where the handle is on that line now
} GunsControls;

// Where the page's controls are now, for the app to draw them there. Returns what they are, as GunsFeedback.buttons
// says: GUNS_BUTTONS_NONE, and nothing in the struct, when the page has none.
uint32_t guns_controls(const GunsEngine *engine, GunsControls *controls);

// This phone can say how it is held, so the game may offer to steer by it.
void guns_can_tilt(GunsEngine *engine);

typedef struct GunsAxes {
    float right[3]; // the phone's right-hand edge, as it lies when the phone is held upright
    float top[3];   // its top edge
    float out[3];   // out of the glass, at whoever holds it
} GunsAxes;

// How the phone is held, each time it says. Each edge is a unit vector in the frame its motion sensors report in: two
// axes that lie horizontal, as the sensors choose them, and the third straight up. `turned` is how far the picture
// is turned from the way the phone was made to be held, anticlockwise in degrees: 90 with the home bar on the right.
void guns_feel(GunsEngine *engine, double time, const GunsAxes *axes, double turned);

// The phone has stopped saying how it is held. A thumb flies until it does again.
void guns_stop_feeling(GunsEngine *engine);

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
