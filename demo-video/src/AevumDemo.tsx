import React from "react";
import { Audio } from "@remotion/media";
import {
  AbsoluteFill,
  Img,
  Sequence,
  interpolate,
  spring,
  staticFile,
  useCurrentFrame,
  useVideoConfig,
} from "remotion";
import timeline from "./timeline.json";

type SceneDef = (typeof timeline.scenes)[number];

const BG = "linear-gradient(135deg, #070b17 0%, #101935 55%, #091224 100%)";

const IntroScene: React.FC<{ scene: SceneDef }> = ({ scene }) => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();
  const titleIn = spring({ frame, fps, config: { damping: 14, stiffness: 120 } });
  const cardsIn = spring({ frame: frame - 16, fps, config: { damping: 15, stiffness: 110 } });

  const pillars = [
    ["Confirmation of Payee", "Verify who you are paying before funds leave your wallet"],
    ["Guarded tUSD8 Escrow", "On-chain safety checks stop spoofed or mistyped transfers"],
    ["Streaming & Batch Payroll", "Fair cliff vesting and atomic multi-recipient payouts"],
  ];

  return (
    <AbsoluteFill
      style={{
        background: BG,
        color: "#e6ecff",
        fontFamily: "system-ui, -apple-system, Segoe UI, Roboto, sans-serif",
        justifyContent: "center",
        alignItems: "center",
        padding: 90,
      }}
    >
      <div
        style={{
          padding: "10px 24px",
          borderRadius: 999,
          border: "1px solid #335599",
          background: "rgba(79, 140, 255, 0.14)",
          color: "#7eb0ff",
          fontSize: 22,
          fontWeight: 600,
          marginBottom: 28,
          opacity: interpolate(titleIn, [0, 1], [0, 1]),
        }}
      >
        {scene.badge}
      </div>

      <h1
        style={{
          fontSize: 108,
          margin: 0,
          fontWeight: 800,
          letterSpacing: -2,
          transform: `translateY(${interpolate(titleIn, [0, 1], [40, 0])}px)`,
          opacity: interpolate(titleIn, [0, 1], [0, 1]),
        }}
      >
        {scene.title}
      </h1>

      <p
        style={{
          fontSize: 34,
          color: "#a7b8df",
          marginTop: 18,
          maxWidth: 1280,
          textAlign: "center",
          opacity: interpolate(titleIn, [0, 1], [0, 1]),
        }}
      >
        {"subtitle" in scene ? scene.subtitle : ""}
      </p>

      <div
        style={{
          display: "flex",
          gap: 28,
          marginTop: 56,
          opacity: interpolate(cardsIn, [0, 1], [0, 1]),
          transform: `translateY(${interpolate(cardsIn, [0, 1], [35, 0])}px)`,
        }}
      >
        {pillars.map(([head, desc]) => (
          <div
            key={head}
            style={{
              width: 480,
              padding: "28px 30px",
              borderRadius: 16,
              background: "rgba(20, 28, 51, 0.9)",
              border: "1px solid #283a66",
              boxShadow: "0 20px 50px rgba(0,0,0,0.45)",
            }}
          >
            <div style={{ fontSize: 26, fontWeight: 700, color: "#4f8cff", marginBottom: 10 }}>
              {head}
            </div>
            <div style={{ fontSize: 21, color: "#c9d6f5", lineHeight: 1.4 }}>{desc}</div>
          </div>
        ))}
      </div>
    </AbsoluteFill>
  );
};

const ShotScene: React.FC<{ scene: SceneDef }> = ({ scene }) => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();
  const enter = spring({ frame, fps, config: { damping: 16, stiffness: 120 } });
  const zoom = interpolate(frame, [0, scene.frames], [1.0, 1.035], {
    extrapolateRight: "clamp",
  });
  const fadeOut = interpolate(frame, [scene.frames - 12, scene.frames], [1, 0], {
    extrapolateLeft: "clamp",
    extrapolateRight: "clamp",
  });

  return (
    <AbsoluteFill
      style={{
        background: BG,
        color: "#e6ecff",
        fontFamily: "system-ui, -apple-system, Segoe UI, Roboto, sans-serif",
        padding: "36px 72px 135px 72px",
        opacity: fadeOut,
      }}
    >
      <div
        style={{
          display: "flex",
          justifyContent: "space-between",
          alignItems: "center",
          marginBottom: 22,
          transform: `translateY(${interpolate(enter, [0, 1], [-18, 0])}px)`,
          opacity: interpolate(enter, [0, 1], [0, 1]),
        }}
      >
        <div style={{ fontSize: 38, fontWeight: 750 }}>{scene.title}</div>
        <div
          style={{
            padding: "8px 20px",
            borderRadius: 999,
            background: "rgba(34, 197, 94, 0.14)",
            border: "1px solid #22c55e",
            color: "#86efac",
            fontSize: 20,
            fontWeight: 600,
          }}
        >
          {scene.badge}
        </div>
      </div>

      <div
        style={{
          flex: 1,
          display: "flex",
          justifyContent: "center",
          alignItems: "center",
          borderRadius: 20,
          overflow: "hidden",
          border: "1px solid #2c4070",
          boxShadow: "0 28px 80px rgba(0, 0, 0, 0.65)",
          background: "#0d1428",
          padding: 24,
          transform: `scale(${interpolate(enter, [0, 1], [0.96, 1])})`,
          opacity: interpolate(enter, [0, 1], [0, 1]),
        }}
      >
        {"shot" in scene && scene.shot ? (
          <Img
            src={staticFile(scene.shot)}
            style={{
              maxWidth: "100%",
              maxHeight: "100%",
              objectFit: "contain",
              borderRadius: 12,
              transform: `scale(${zoom})`,
            }}
          />
        ) : null}
      </div>
    </AbsoluteFill>
  );
};

const OutroScene: React.FC<{ scene: SceneDef }> = ({ scene }) => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();
  const enter = spring({ frame, fps, config: { damping: 14, stiffness: 110 } });

  const highlights = [
    ["Anti-Poisoning", "Catches lookalike spoof wallets instantly"],
    ["Guarded Escrow", "On-chain payee verification before funds move"],
    ["Fair Payroll", "Linear cliff streams & all-or-nothing batch runs"],
    ["1-Command Docker", "13 MB hardened image, ready to run anywhere"],
  ];

  return (
    <AbsoluteFill
      style={{
        background: BG,
        color: "#e6ecff",
        fontFamily: "system-ui, -apple-system, Segoe UI, Roboto, sans-serif",
        justifyContent: "center",
        alignItems: "center",
        padding: 90,
      }}
    >
      <h2
        style={{
          fontSize: 64,
          margin: 0,
          fontWeight: 800,
          opacity: interpolate(enter, [0, 1], [0, 1]),
          transform: `translateY(${interpolate(enter, [0, 1], [30, 0])}px)`,
        }}
      >
        {scene.title}
      </h2>

      <div
        style={{
          display: "grid",
          gridTemplateColumns: "1fr 1fr",
          gap: 28,
          marginTop: 48,
          width: 1320,
          opacity: interpolate(enter, [0, 1], [0, 1]),
        }}
      >
        {highlights.map(([val, lbl]) => (
          <div
            key={val}
            style={{
              padding: "30px 34px",
              borderRadius: 16,
              background: "rgba(20, 28, 51, 0.92)",
              border: "1px solid #2e4274",
            }}
          >
            <div style={{ fontSize: 42, fontWeight: 800, color: "#22c55e" }}>{val}</div>
            <div style={{ fontSize: 24, color: "#c2d2f6", marginTop: 8 }}>{lbl}</div>
          </div>
        ))}
      </div>

      <div
        style={{
          marginTop: 52,
          padding: "16px 32px",
          borderRadius: 12,
          background: "rgba(79, 140, 255, 0.16)",
          border: "1px solid #4f8cff",
          fontSize: 28,
          fontWeight: 700,
          color: "#9bc1ff",
        }}
      >
        {scene.badge}
      </div>
    </AbsoluteFill>
  );
};

export const AevumDemo: React.FC = () => {
  const frame = useCurrentFrame();
  const totalFrames = timeline.scenes.reduce((acc, s) => acc + s.frames, 0);
  let cursor = 0;

  return (
    <AbsoluteFill style={{ background: "#070b17" }}>
      {timeline.scenes.map((scene) => {
        const start = cursor;
        cursor += scene.frames;
        return (
          <Sequence key={scene.id} from={start} durationInFrames={scene.frames}>
            <Audio src={staticFile(scene.audio)} />
            {scene.kind === "intro" ? (
              <IntroScene scene={scene} />
            ) : scene.kind === "outro" ? (
              <OutroScene scene={scene} />
            ) : (
              <ShotScene scene={scene} />
            )}
            <div
              style={{
                position: "absolute",
                bottom: 24,
                left: 80,
                right: 80,
                padding: "14px 26px",
                borderRadius: 12,
                background: "rgba(7, 11, 23, 0.88)",
                border: "1px solid #26365e",
                color: "#e6ecff",
                fontFamily: "system-ui, -apple-system, Segoe UI, Roboto, sans-serif",
                fontSize: 22,
                textAlign: "center",
                lineHeight: 1.35,
              }}
            >
              {scene.narration}
            </div>
          </Sequence>
        );
      })}

      {/* Global progress bar */}
      <div
        style={{
          position: "absolute",
          bottom: 0,
          left: 0,
          height: 6,
          width: `${(frame / Math.max(1, totalFrames)) * 100}%`,
          background: "linear-gradient(90deg, #4f8cff, #22c55e)",
        }}
      />
    </AbsoluteFill>
  );
};
