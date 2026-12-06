import React from "react";
import { Composition } from "remotion";
import { AevumDemo } from "./AevumDemo";
import timeline from "./timeline.json";

const totalFrames = timeline.scenes.reduce((acc, s) => acc + s.frames, 0);

export const RemotionRoot: React.FC = () => {
  return (
    <Composition
      id="AevumCoPDemo"
      component={AevumDemo}
      durationInFrames={totalFrames}
      fps={timeline.fps}
      width={1920}
      height={1080}
    />
  );
};
