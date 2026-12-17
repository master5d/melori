import { describe, it, expect } from "vitest";
import { PrompterSettings } from "./PrompterSettings";
import { PrompterStage } from "./PrompterStage";

describe("Prompter components", () => {
  it("exports PrompterSettings as a valid React component", () => {
    expect(PrompterSettings).toBeDefined();
    expect(typeof PrompterSettings).toBe("function");
  });

  it("exports PrompterStage as a valid React component", () => {
    expect(PrompterStage).toBeDefined();
    expect(typeof PrompterStage).toBe("function");
  });
});
