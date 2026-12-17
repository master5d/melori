import { describe, it, expect, beforeEach } from "vitest";
import {
  usePrompterStore,
  PROMPTER_DEFAULTS,
  PROMPTER_BOUNDS,
} from "./prompterStore";

describe("prompterStore", () => {
  beforeEach(() => {
    usePrompterStore.getState().resetDefaults();
  });

  it("initializes with default values from spec §5", () => {
    const state = usePrompterStore.getState();
    expect(state.fontPx).toBe(PROMPTER_DEFAULTS.fontPx);
    expect(state.colChars).toBe(PROMPTER_DEFAULTS.colChars);
    expect(state.maxWords).toBe(PROMPTER_DEFAULTS.maxWords);
    expect(state.anchors).toBe(true);
    expect(state.leadSec).toBe(PROMPTER_DEFAULTS.leadSec);
    expect(state.gapSec).toBe(PROMPTER_DEFAULTS.gapSec);
    expect(state.tempo).toBe(PROMPTER_DEFAULTS.tempo);
    expect(state.mirror).toBe(false);
    expect(state.mode).toBe("voice");
    expect(state.script).toBe("");
  });

  it("clamps fontPx within bounds [24, 160]", () => {
    const { setFontPx } = usePrompterStore.getState();

    setFontPx(10);
    expect(usePrompterStore.getState().fontPx).toBe(PROMPTER_BOUNDS.fontPx.min);

    setFontPx(200);
    expect(usePrompterStore.getState().fontPx).toBe(PROMPTER_BOUNDS.fontPx.max);

    setFontPx(72);
    expect(usePrompterStore.getState().fontPx).toBe(72);
  });

  it("clamps colChars within bounds [10, 40]", () => {
    const { setColChars } = usePrompterStore.getState();

    setColChars(5);
    expect(usePrompterStore.getState().colChars).toBe(
      PROMPTER_BOUNDS.colChars.min,
    );

    setColChars(50);
    expect(usePrompterStore.getState().colChars).toBe(
      PROMPTER_BOUNDS.colChars.max,
    );

    setColChars(25);
    expect(usePrompterStore.getState().colChars).toBe(25);
  });

  it("clamps maxWords within bounds [2, 4]", () => {
    const { setMaxWords } = usePrompterStore.getState();

    setMaxWords(1);
    expect(usePrompterStore.getState().maxWords).toBe(
      PROMPTER_BOUNDS.maxWords.min,
    );

    setMaxWords(10);
    expect(usePrompterStore.getState().maxWords).toBe(
      PROMPTER_BOUNDS.maxWords.max,
    );

    setMaxWords(3);
    expect(usePrompterStore.getState().maxWords).toBe(3);
  });

  it("clamps leadSec and gapSec within bounds [0, 5]", () => {
    const { setLeadSec, setGapSec } = usePrompterStore.getState();

    setLeadSec(-1);
    expect(usePrompterStore.getState().leadSec).toBe(0);
    setLeadSec(10);
    expect(usePrompterStore.getState().leadSec).toBe(5);
    setLeadSec(3.5);
    expect(usePrompterStore.getState().leadSec).toBe(3.5);

    setGapSec(-2);
    expect(usePrompterStore.getState().gapSec).toBe(0);
    setGapSec(8);
    expect(usePrompterStore.getState().gapSec).toBe(5);
    setGapSec(2.5);
    expect(usePrompterStore.getState().gapSec).toBe(2.5);
  });

  it("clamps tempo within bounds [0.4, 3]", () => {
    const { setTempo } = usePrompterStore.getState();

    setTempo(0.1);
    expect(usePrompterStore.getState().tempo).toBe(0.4);

    setTempo(4.5);
    expect(usePrompterStore.getState().tempo).toBe(3);

    setTempo(1.25);
    expect(usePrompterStore.getState().tempo).toBe(1.25);
  });

  it("updates anchors and mirror booleans", () => {
    const { setAnchors, setMirror } = usePrompterStore.getState();

    setAnchors(false);
    expect(usePrompterStore.getState().anchors).toBe(false);

    setMirror(true);
    expect(usePrompterStore.getState().mirror).toBe(true);
  });

  it("handles mode updates with validation", () => {
    const { setMode } = usePrompterStore.getState();

    setMode("auto");
    expect(usePrompterStore.getState().mode).toBe("auto");

    setMode("manual");
    expect(usePrompterStore.getState().mode).toBe("manual");

    setMode("voice");
    expect(usePrompterStore.getState().mode).toBe("voice");

    // Invalid fallback
    // @ts-expect-error testing invalid mode
    setMode("invalid-mode");
    expect(usePrompterStore.getState().mode).toBe("voice");
  });

  it("updates script and resets defaults", () => {
    const { setScript, setFontPx, resetDefaults } = usePrompterStore.getState();

    setScript("test script content");
    setFontPx(100);
    expect(usePrompterStore.getState().script).toBe("test script content");
    expect(usePrompterStore.getState().fontPx).toBe(100);

    resetDefaults();
    expect(usePrompterStore.getState().script).toBe("");
    expect(usePrompterStore.getState().fontPx).toBe(PROMPTER_DEFAULTS.fontPx);
  });
});
