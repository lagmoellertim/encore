import React, { useEffect, useRef } from 'react';

interface VideoCanvasProps {
  wsUrl: string | null;
  isPlaying?: boolean;
  className?: string;
}

const VERTEX_SHADER_SRC = `
  attribute vec2 a_position;
  attribute vec2 a_texCoord;
  varying vec2 v_texCoord;
  uniform vec2 u_scale;

  void main() {
    gl_Position = vec4(a_position * u_scale, 0.0, 1.0);
    v_texCoord = a_texCoord;
  }
`;

const FRAGMENT_SHADER_SRC = `
  precision mediump float;
  varying vec2 v_texCoord;
  uniform sampler2D u_image;
  uniform float u_blur;
  uniform float u_brightness;

  void main() {
    if (u_blur > 0.0) {
      // 9-tap soft blur for ambient aspect-ratio gradient fill
      vec2 offset = vec2(1.0 / 160.0, 1.0 / 90.0) * u_blur;
      vec4 col = texture2D(u_image, v_texCoord) * 0.22;
      col += texture2D(u_image, v_texCoord + vec2(-offset.x, -offset.y)) * 0.09;
      col += texture2D(u_image, v_texCoord + vec2(0.0, -offset.y)) * 0.12;
      col += texture2D(u_image, v_texCoord + vec2(offset.x, -offset.y)) * 0.09;
      col += texture2D(u_image, v_texCoord + vec2(-offset.x, 0.0)) * 0.12;
      col += texture2D(u_image, v_texCoord + vec2(offset.x, 0.0)) * 0.12;
      col += texture2D(u_image, v_texCoord + vec2(-offset.x, offset.y)) * 0.09;
      col += texture2D(u_image, v_texCoord + vec2(0.0, offset.y)) * 0.12;
      col += texture2D(u_image, v_texCoord + vec2(offset.x, offset.y)) * 0.09;
      gl_FragColor = vec4(col.rgb * u_brightness, 1.0);
    } else {
      gl_FragColor = vec4(texture2D(u_image, v_texCoord).rgb * u_brightness, 1.0);
    }
  }
`;

function createShader(gl: WebGLRenderingContext, type: number, source: string): WebGLShader | null {
  const shader = gl.createShader(type);
  if (!shader) return null;
  gl.shaderSource(shader, source);
  gl.compileShader(shader);
  if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
    console.error('Shader compile error:', gl.getShaderInfoLog(shader));
    gl.deleteShader(shader);
    return null;
  }
  return shader;
}

function initWebGL(canvas: HTMLCanvasElement) {
  const gl = canvas.getContext('webgl', {
    alpha: false,
    antialias: false,
    depth: false,
    preserveDrawingBuffer: true,
    powerPreference: 'high-performance',
  }) as WebGLRenderingContext | null;

  if (!gl) return null;

  const vertShader = createShader(gl, gl.VERTEX_SHADER, VERTEX_SHADER_SRC);
  const fragShader = createShader(gl, gl.FRAGMENT_SHADER, FRAGMENT_SHADER_SRC);
  if (!vertShader || !fragShader) return null;

  const program = gl.createProgram();
  if (!program) return null;

  gl.attachShader(program, vertShader);
  gl.attachShader(program, fragShader);
  gl.linkProgram(program);

  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
    console.error('WebGL link error:', gl.getProgramInfoLog(program));
    return null;
  }

  gl.useProgram(program);

  // Quad covering [-1, 1] screen space with UVs [0, 1]
  const positionBuffer = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, positionBuffer);
  gl.bufferData(
    gl.ARRAY_BUFFER,
    new Float32Array([
      -1, -1, 0, 1,
       1, -1, 1, 1,
      -1,  1, 0, 0,
       1,  1, 1, 0,
    ]),
    gl.STATIC_DRAW
  );

  const FSIZE = Float32Array.BYTES_PER_ELEMENT;
  const aPosition = gl.getAttribLocation(program, 'a_position');
  gl.enableVertexAttribArray(aPosition);
  gl.vertexAttribPointer(aPosition, 2, gl.FLOAT, false, FSIZE * 4, 0);

  const aTexCoord = gl.getAttribLocation(program, 'a_texCoord');
  gl.enableVertexAttribArray(aTexCoord);
  gl.vertexAttribPointer(aTexCoord, 2, gl.FLOAT, false, FSIZE * 4, FSIZE * 2);

  const uScaleLoc = gl.getUniformLocation(program, 'u_scale');
  const uBlurLoc = gl.getUniformLocation(program, 'u_blur');
  const uBrightnessLoc = gl.getUniformLocation(program, 'u_brightness');

  const texture = gl.createTexture();
  gl.bindTexture(gl.TEXTURE_2D, texture);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);

  return { gl, texture, uScaleLoc, uBlurLoc, uBrightnessLoc };
}

export const VideoCanvas: React.FC<VideoCanvasProps> = ({
  wsUrl,
  isPlaying = true,
  className = '',
}) => {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const pendingBitmapRef = useRef<ImageBitmap | null>(null);
  const activeBitmapRef = useRef<ImageBitmap | null>(null);
  const wsRef = useRef<WebSocket | null>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;

    // Initialize WebGL with 2D fallback
    const webglCtx = initWebGL(canvas);
    const ctx2d = !webglCtx ? canvas.getContext('2d') : null;

    let animId: number;
    let isMounted = true;

    // Render loop locked to 60 FPS requestAnimationFrame
    const render = () => {
      if (!isMounted) return;

      const nextBitmap = pendingBitmapRef.current;
      if (nextBitmap && nextBitmap !== activeBitmapRef.current) {
        if (webglCtx) {
          const { gl, texture, uScaleLoc, uBlurLoc, uBrightnessLoc } = webglCtx;
          gl.viewport(0, 0, canvas.width, canvas.height);
          gl.bindTexture(gl.TEXTURE_2D, texture);
          gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, nextBitmap);

          const canvasAspect = canvas.width / canvas.height;
          const videoAspect = nextBitmap.width / nextBitmap.height;
          const hasAspectMismatch = Math.abs(canvasAspect - videoAspect) > 0.01;

          if (hasAspectMismatch) {
            // Pass 1: Ambient background to fill borders with matching soft video gradient
            gl.uniform2f(uScaleLoc, 1.0, 1.0);
            gl.uniform1f(uBlurLoc, 4.5);
            gl.uniform1f(uBrightnessLoc, 0.7);
            gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);

            // Pass 2: Crisp, unblurred video preserving true aspect ratio in the center
            const fgXScale = canvasAspect > videoAspect ? videoAspect / canvasAspect : 1.0;
            const fgYScale = canvasAspect > videoAspect ? 1.0 : canvasAspect / videoAspect;
            gl.uniform2f(uScaleLoc, fgXScale, fgYScale);
            gl.uniform1f(uBlurLoc, 0.0);
            gl.uniform1f(uBrightnessLoc, 1.0);
            gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
          } else {
            // Perfect match: single sharp pass
            gl.uniform2f(uScaleLoc, 1.0, 1.0);
            gl.uniform1f(uBlurLoc, 0.0);
            gl.uniform1f(uBrightnessLoc, 1.0);
            gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
          }
        } else if (ctx2d) {
          const canvasAspect = canvas.width / canvas.height;
          const videoAspect = nextBitmap.width / nextBitmap.height;
          const hasAspectMismatch = Math.abs(canvasAspect - videoAspect) > 0.01;

          if (hasAspectMismatch) {
            ctx2d.save();
            ctx2d.filter = 'blur(28px) brightness(0.7) saturate(1.2)';
            ctx2d.drawImage(nextBitmap, 0, 0, canvas.width, canvas.height);
            ctx2d.restore();

            const targetW = canvasAspect > videoAspect ? canvas.height * videoAspect : canvas.width;
            const targetH = canvasAspect > videoAspect ? canvas.height : canvas.width / videoAspect;
            const ox = (canvas.width - targetW) / 2;
            const oy = (canvas.height - targetH) / 2;
            ctx2d.drawImage(nextBitmap, ox, oy, targetW, targetH);
          } else {
            ctx2d.drawImage(nextBitmap, 0, 0, canvas.width, canvas.height);
          }
        }

        // Close old active bitmap to free GPU memory
        if (activeBitmapRef.current) {
          activeBitmapRef.current.close();
        }
        activeBitmapRef.current = nextBitmap;
        pendingBitmapRef.current = null;
      }

      animId = requestAnimationFrame(render);
    };

    animId = requestAnimationFrame(render);

    // Keep canvas resolution synced to container
    const updateSize = () => {
      if (!canvas || !canvas.parentElement) return;
      const rect = canvas.parentElement.getBoundingClientRect();
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      const w = Math.round(rect.width * dpr);
      const h = Math.round(rect.height * dpr);
      if (w > 0 && h > 0 && (canvas.width !== w || canvas.height !== h)) {
        canvas.width = w;
        canvas.height = h;
      }
    };

    updateSize();
    const resizeObserver = new ResizeObserver(updateSize);
    if (canvas.parentElement) {
      resizeObserver.observe(canvas.parentElement);
    }

    return () => {
      isMounted = false;
      cancelAnimationFrame(animId);
      resizeObserver.disconnect();
      if (activeBitmapRef.current) {
        activeBitmapRef.current.close();
        activeBitmapRef.current = null;
      }
      if (pendingBitmapRef.current) {
        pendingBitmapRef.current.close();
        pendingBitmapRef.current = null;
      }
    };
  }, []);

  // WebSocket Connection & Frame Receiving
  useEffect(() => {
    if (!wsUrl) return;

    let ws: WebSocket | null = null;
    let isSubscribed = true;

    try {
      ws = new WebSocket(wsUrl);
      ws.binaryType = 'arraybuffer';
      wsRef.current = ws;

      let frameCount = 0;
      ws.onopen = () => {
        console.log('[VideoCanvas] Connected to video WebSocket:', wsUrl);
      };

      ws.onmessage = async (event: MessageEvent) => {
        if (!isSubscribed) return;

        try {
          const blob = new Blob([event.data], { type: 'image/jpeg' });
          const bitmap = await createImageBitmap(blob);

          if (!isSubscribed) {
            bitmap.close();
            return;
          }

          frameCount++;
          if (frameCount === 1 || frameCount % 120 === 0) {
            console.log(`[VideoCanvas] Decoded frame #${frameCount}: ${bitmap.width}x${bitmap.height}`);
          }

          // If a pending bitmap was waiting and wasn't rendered yet, close it now
          if (pendingBitmapRef.current && pendingBitmapRef.current !== activeBitmapRef.current) {
            pendingBitmapRef.current.close();
          }
          pendingBitmapRef.current = bitmap;
        } catch (err) {
          console.warn('[VideoCanvas] Failed to decode image frame:', err);
        }
      };

      ws.onerror = (err) => {
        console.warn('VideoCanvas WebSocket error:', err);
      };
    } catch (e) {
      console.warn('Failed to connect to video stream WebSocket:', e);
    }

    return () => {
      isSubscribed = false;
      if (ws) {
        ws.close();
      }
    };
  }, [wsUrl]);

  return (
    <canvas
      ref={canvasRef}
      className={className}
      style={{
        display: 'block',
        pointerEvents: 'none',
      }}
    />
  );
};
