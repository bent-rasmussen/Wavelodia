#include "pmplay.h"
#include "pmp_main.h"
#include "pmp_mix.h"
#include "tables.h"
#include <string.h>
void lockMixer(void) {}
void unlockMixer(void) {}
bool openMixer(int32_t f, int32_t s) { return true; }
void closeMixer(void) {}
int32_t ref_load(const char *name, int32_t rate) {
	/* It leaves a pattern delay behind for the next song. */
	memset(&song, 0, sizeof (song));
	if (!initMusic(rate, 1024, true, true)) return -1;
	if (!loadMusic(name)) return 1;
	stopMusic();
	mix_Init((rate * 5 / 2) + 16);
	/* As loud as in mixer.rs. */
	dump_Init(rate, 10, 0);
	return 0;
}
/* One tick of sound. Gives its length, and where in the song it is. */
int32_t ref_tick(int16_t *out, int32_t *state) {
	state[0] = song.songPos; state[1] = song.pattPos; state[2] = song.timer; state[3] = song.tempo;
	return dump_GetFrame(out) / 4;
}
