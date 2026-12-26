#include "dig.h"
#include "digread.h"
#include "digcmd.h"
#include "digadl.h"
/* Every block lies far from the next, with nothing but zeros behind it: the player for the Gravis takes the distance
** between samples, and reads on behind the end of a pattern. What it reads there is then the same every time. */
#define APART (256 * 1024)
#define POOL (192 * 1024 * 1024)
static uint8_t *pool;
static size_t taken;
static const uint8_t *file;
static uint32_t file_length;
static void emptypool(void) {
	free(pool);
	pool = (uint8_t *)calloc(POOL, 1);
	taken = 0;
}
static void *give(size_t n) {
	/* A sample that is not there is at 0, and only 32 bits of a distance are looked at: stay away from there as well. */
	while (pool != NULL && (uint32_t)((uintptr_t)(pool + taken) + APART) < 2 * APART + (uint32_t)n) taken += APART;
	if (pool == NULL || n > POOL || taken + n + 2 * APART > POOL) return NULL;
	uint8_t *p = pool + taken;
	taken += (n + 2 * APART - 1) / APART * APART;
	return p;
}
/* Some songs keep st3play in a loop for good. More turns than this in one tick, and it is one of them. */
#define MOST_TURNS 1000000
static int32_t turns;
static bool turn(void) { return ++turns < MOST_TURNS; }
#define while(c) while (turn() && (c))
#define malloc(n) give(n)
#define free(p) ((void)(p))
/* All in one piece, so that what is static can be reached. The table of sinc.c is not needed: we stop before that. */
#include "digdata.c"
#include "dig.c"
#include "digread.c"
#include "digcmd.c"
#include "digamg.c"
#include "digadl.c"
#include "dig_gus.c"
#include "load.c"
#include "mixer/gus_gf1.c"
#include "mixer/sbpro.c"
#include "opl2/opl2.c"
bool renderToWavFlag;
void lockMixer(void) {}
void unlockMixer(void) {}
bool openMixer(int32_t f, int32_t s) { return true; }
void closeMixer(void) {}

static bool fm;
static uint64_t pcm_at, fm_at;

/* Where st3play may not do what Scream Tracker or the card did. It is left as it is, unless we are told to mend it. */
enum {
	/* setspd() shifts the remainder of a pitch above 65535 Hz into the sign, and all of the speed is lost by it. The
	** processor divided without a sign. */
	MEND_SPEED = 1,
	/* A tick on a Sound Blaster is a whole number of frames for the mixer, and not as long as they would take at the rate
	** that the program believed in. */
	MEND_TICKS = 2,
	/* checkheader() makes stereo louder, but the mixer does not look at what it makes. Without a loudness it was 48. */
	MEND_LEVEL = 4,
	/* The first eight channels of a Sound Blaster are on the left, as on a Gravis. */
	MEND_SIDES = 8,
	/* On a Sound Blaster the way back in a loop is a signed number of 16 bits. One of more than 32768 points goes forward
	** then, and the note falls silent. In registers of 16 bits it came out right. */
	MEND_LOOPS = 16,
};
static int32_t mend;

static void long_loops(void) {
	for (int32_t i = 0; i < ST3_PCM_CHANNELS; i++) {
		zchn_t *ch = &song._zchn[i];
		if (ch->m_pos >= 65536 && ch->m_pos != 0xFFFFFFFF && ch->m_loop != 65535 && ch->m_end > ch->m_loop + 32768) ch->m_pos -= 65536;
	}
}

/* Whether a speed is lost, and puts it right if we are to. The pitch is still there for the AdLib. */
static bool lost_speed(void) {
	bool lost = false;
	for (int32_t i = 0; i < 16; i++) {
		zchn_t *ch = &song._zchn[i];
		if (ch->m_speed >> 31 == 0) continue;
		lost = true;
		const uint32_t hz = ((uint32_t)ch->addherzhi << 16) | ch->addherzlo, rate = audio.notemixingspeed;
		if (mend & MEND_SPEED) ch->m_speed = ((hz / rate) << 16) | (((hz % rate) << 16) / rate);
	}
	return lost;
}

double ref_rate(void) { return audio.soundcardtype == SOUNDCARD_GUS ? GUS_GetOutputRate() : SBPro_GetOutputRate(); }
double ref_fm_rate(void) { return OPL2_OUTPUT_RATE; }

static uint32_t number(uint32_t at, int32_t bytes) {
	uint32_t v = 0;
	for (int32_t i = 0; i < bytes; i++) if (at + i < file_length) v |= (uint32_t)file[at + i] << (8 * i);
	return v;
}

/* A sample that has points but no place in the file. checkins() then writes near address 0. */
static bool crashes_loader(void) {
	if (file_length < sizeof (ds_fileheader)) return false;
	for (uint32_t i = 0; i < number(34, 2); i++) {
		const uint32_t at = number(96 + number(32, 2) + 2 * i, 2) << 4;
		if (number(at, 1) == 1 && number(at + 14, 2) == 0 && number(at + 16, 4) != 0) return true;
	}
	return false;
}

/* The next row is looked for in a pattern that nobody has loaded: the table of them ends at 100, and then come the
** instruments. A row 0 needs no looking, and such a pattern is empty then. */
static bool lost_pattern(void) {
	return song.musiccount == 0 && song.patterndelay <= 0 && song.np_patoff == -1 && song.np_row > 0 && song.np_pat > MAX_PATTERNS && song.patp[song.np_pat] != NULL;
}

/* More was read than the pattern has. In the pool there are zeros, which are empty rows; elsewhere it is a matter of luck. */
static bool behind_pattern(void) {
	if (song.np_pat >= song.header.patnum || song.np_patseg == NULL) return false;
	const uint32_t at = number(96 + song.header.ordnum + 2 * (song.header.insnum + song.np_pat), 2) << 4;
	return song.np_row >= 64 || (song.np_patoff != -1 && (uint16_t)song.np_patoff > number(at, 2) - 2);
}

/* info: the card, whether it is stereo, voices of the Gravis, whether there is a channel for the AdLib. */
int32_t ref_load(const uint8_t *data, uint32_t length, int32_t card, int32_t mended, int32_t *info) {
	mend = mended;
	closeMusic();
	memset(&song, 0, sizeof (song));
	memset(&audio, 0, sizeof (audio));
	emptypool();
	turns = 0;
	file = data;
	file_length = length;
	if (crashes_loader()) return 5;
	audio.outputFreq = 44100;
	if (!load_st3_from_ram(data, length, card)) return 1;
	if (!zplaysong(0)) return 2;
	if (turns >= MOST_TURNS) return 3;
	if (audio.soundcardtype == SOUNDCARD_SBPRO && (mend & MEND_LEVEL)) {
		song.header.mastermul = song.header.mastermul != 0 ? audio.mastermul : 48;
		SBPro_Init(audio.outputFreq, song.stereomode ? 210 : 233);
	}
	/* Which tempo it is at is all we want to know from here on. */
	for (int32_t i = 0; i < 256; i++) audio.bpm2SamplesPerTickInt[i] = i == 0 ? 1 : i;
	audio.samplesPerTickInt = 0;
	settempo(song.header.inittempo != 0 ? song.header.inittempo : 125);
	/* It has no first tempo, and would play all of the song at once. */
	if (audio.samplesPerTickInt == 0) return 4;
	/* Without its high-pass filter OutputOPL2Sample() gives just what the chip does. */
	filter.a0 = filter.b1 = filter.lastSample = 0.0f;
	pcm_at = fm_at = 0;
	fm = false;
	for (int32_t i = 0; i < 32; i++) fm |= song.header.channel[i] >= 16 && song.header.channel[i] <= 24;
	info[0] = audio.soundcardtype; info[1] = song.stereomode; info[2] = song.header.ultraclick; info[3] = fm;
	return 0;
}

/* As in zplaysong(), for a rate that is not a whole number. */
static uint32_t frames(double rate, uint64_t *at) {
	const int32_t bpm = audio.samplesPerTickInt;
	double dHz;
	if (audio.soundcardtype == SOUNDCARD_GUS) {
		int32_t hz = (bpm * 50) / 125;
		if (hz < 19) hz = 19;
		dHz = (157500000.0 / 132.0) / (double)(1193180 / hz);
	} else {
		const double believed = mend & MEND_TICKS ? ref_rate() : audio.notemixingspeed;
		dHz = believed / (double)((audio.notemixingspeed * 125) / (bpm * 50));
	}
	*at += (uint64_t)((rate / dHz * (UINT32_MAX+1.0)) + 0.5);
	const uint32_t n = (uint32_t)(*at >> 32);
	*at &= UINT32_MAX;
	return n;
}

/* One tick of sound: how many frames, or -1 if st3play would never come out of it, or -2 if it would crash.
** state: order, row and tick within the row, the frames of the AdLib, whether it has read behind the pattern, and
** whether a speed is lost. */
int32_t ref_tick(int16_t *pcm, int16_t *opl, int32_t *state) {
	state[0] = song.np_ord - 1;
	state[1] = song.np_row - (song.musiccount == 0 && song.patterndelay > 0);
	state[2] = song.musiccount;
	turns = 0;
	if (lost_pattern()) return -2;
	dorow();
	state[4] = behind_pattern();
	state[5] = lost_speed();
	updateregs();
	if (turns >= MOST_TURNS) return -1;
	/* A sample that is not in the file is at 0, and a voice that begins a little into it reads what no program may. One
	** that begins behind its end stops before it reads. */
	for (int32_t i = 0; i < GF1_MAX_VOICES && audio.soundcardtype == SOUNDCARD_GUS; i++) {
		const gusVoice_t *v = &gusVoice[i];
		if (!(v->SACI & (SACI_STOPPED | SACI_STOP)) && v->SA != NULL && (uintptr_t)v->SA < 65536 && v->SA < v->SAE) return -2;
	}
	const int32_t n = frames(ref_rate(), &pcm_at);
	for (int32_t i = 0; i < n; i++) {
		float l, r;
		if (audio.soundcardtype == SOUNDCARD_GUS) outputGUSSample(&l, &r);
		else if (mend & MEND_SIDES) outputSBProSample(&r, &l);
		else outputSBProSample(&l, &r);
		if (mend & MEND_LOOPS) long_loops();
		*pcm++ = (int16_t)(l * 32768.0f);
		*pcm++ = (int16_t)(r * 32768.0f);
	}
	state[3] = fm ? frames(OPL2_OUTPUT_RATE, &fm_at) : 0;
	/* As in musmixer(), the chip stands still until the first thing is played on it. */
	for (int32_t i = 0; i < state[3]; i++) *opl++ = song.adlibused ? (int16_t)(OutputOPL2Sample() * 32768.0f) : 0;
	return n;
}
