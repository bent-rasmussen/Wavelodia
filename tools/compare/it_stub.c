#include "it_structs.h"
#include "it_music.h"
#include "it_d_rm.h"
#include "it2drivers/sb16mmx.h"
void lockMixer(void) {}
void unlockMixer(void) {}
bool openMixer(int32_t f, int32_t s) { return true; }
void closeMixer(void) {}
int32_t ref_load(const char *name, int32_t rate) {
	if (!Music_Init(rate, 1024, DRIVER_SB16MMX)) return -1;
	int32_t r = Music_LoadFromFile(name);
	if (r != LOAD_OK) return r == 0 ? 99 : r;
	Music_PrepareWAVRender();
	return 0;
}
/* One tick: 7 numbers per slave channel into regs, sound into out. Gives its length, or -1 when the song is over. */
int32_t ref_tick(int16_t *out, int32_t *regs) {
	Update();
	if (Song.StopSong) { Song.StopSong = false; return -1; }
	slaveChn_t *sc = sChn;
	for (int32_t i = 0; i < 128; i++, sc++) {
		*regs++ = sc->Flags; *regs++ = sc->Frequency; *regs++ = sc->FinalVol32768; *regs++ = sc->FinalPan; *regs++ = sc->Smp; *regs++ = sc->HostChnNum; *regs++ = sc->SamplingPosition;
	}
	*regs++ = Song.CurrentOrder; *regs++ = Song.CurrentRow; *regs++ = Song.Tempo; *regs++ = Song.CurrentTick;
	DriverMixSamples();
	return DriverPostMix(out, 0);
}
void ref_state(int32_t *o) {
	for (int32_t i = 0; i < 128; i++) *o++ = Driver.FilterParameters[i];
	slaveChn_t *sc = sChn;
	for (int32_t i = 0; i < 128; i++, sc++) { *o++ = sc->filtera; *o++ = sc->filterb; *o++ = sc->filterc; *o++ = sc->MIDIBank; *o++ = sc->VolEnvState.CurNode; *o++ = sc->Delta32; *o++ = sc->LeftVolume; *o++ = sc->RightVolume; *o++ = sc->Frac32; *o++ = sc->LoopBegin; *o++ = sc->LoopEnd; *o++ = sc->OldSamples[1]; }
}
