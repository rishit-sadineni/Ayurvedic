import React, {
  Component,
  Suspense,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from 'react';
import { Canvas, useFrame, useThree } from '@react-three/fiber';
import {
  ContactShadows,
  Environment,
  Lightformer,
  OrbitControls,
  useGLTF,
} from '@react-three/drei';
import type { OrbitControls as OrbitControlsImpl } from 'three-stdlib';
import * as THREE from 'three';
import {
  AlertCircle,
  Loader2,
  Pause,
  Play,
  RotateCcw,
  X,
} from 'lucide-react';

const MODEL_PATH = '/models/tulsi-plant.glb?v=4';
const DEFAULT_CAMERA_POS: [number, number, number] = [0.18, 0.46, 4.18];
const DEFAULT_TARGET: [number, number, number] = [0, 0.02, 0];
const LENS_DIAMETER_PX = 186;
const CLEAR_MINT_COLOR = new THREE.Color('#F0F9F7');

interface HoverState {
  active: boolean;
  x: number;
  y: number;
  ndcX: number;
  ndcY: number;
}

interface Tulsi3DViewerProps {
  defaultMagnification?: number;
}

interface TulsiSceneProps {
  autoRotate: boolean;
  reducedMotion: boolean;
  isPausedByVisibility: boolean;
  controlsRef: React.RefObject<OrbitControlsImpl | null>;
  hoverRef: React.MutableRefObject<HoverState>;
  magnification: number;
}

const LENS_VERTEX_SHADER = /* glsl */ `
  varying vec2 vUv;
  void main() {
    vUv = uv;
    gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
  }
`;

const LENS_FRAGMENT_SHADER = /* glsl */ `
  uniform sampler2D tLens;
  varying vec2 vUv;

  void main() {
    vec2 centered = vUv - vec2(0.5);
    float dist = length(centered);

    if (dist > 0.5) discard;

    // Subtle optical convex lens distortion near the glass perimeter
    float r2 = dot(centered, centered);
    vec2 refractedUv = vec2(0.5) + centered * (1.0 - r2 * 0.16);
    vec4 texel = texture2D(tLens, clamp(refractedUv, 0.002, 0.998));

    // Subtle glass specular rim & crisp white border
    float innerEdge = smoothstep(0.462, 0.478, dist);
    float outerAlpha = 1.0 - smoothstep(0.490, 0.500, dist);
    float rimGlow = smoothstep(0.38, 0.47, dist) * 0.05;

    vec3 rgb = texel.rgb + vec3(rimGlow);
    rgb = mix(rgb, vec3(0.99, 0.998, 0.995), innerEdge * 0.95);

    gl_FragColor = vec4(rgb, outerAlpha);
    #include <tonemapping_fragment>
    #include <colorspace_fragment>
  }
`;

const TulsiPlantModel: React.FC<{
  reducedMotion: boolean;
  isPausedByVisibility: boolean;
  plantGroupRef: React.RefObject<THREE.Group | null>;
}> = ({ reducedMotion, isPausedByVisibility, plantGroupRef }) => {
  const { scene } = useGLTF(MODEL_PATH);
  const { gl } = useThree();

  const clonedScene = useMemo(() => {
    const clone = scene.clone(true);
    const maxAniso = Math.min(8, gl.capabilities.getMaxAnisotropy());

    clone.traverse((child) => {
      if (!(child instanceof THREE.Mesh)) return;
      child.receiveShadow = true;

      const mat = child.material;
      if (!(mat instanceof THREE.MeshStandardMaterial)) return;

      if (mat.map) {
        mat.map.anisotropy = maxAniso;
        mat.map.needsUpdate = true;
      }
      if (mat.normalMap) {
        mat.normalMap.anisotropy = maxAniso;
        mat.normalMap.needsUpdate = true;
      }

      if (child.name === 'CeramicPot') {
        child.castShadow = true;
        child.material = new THREE.MeshPhysicalMaterial({
          color: mat.color,
          vertexColors: mat.vertexColors,
          roughness: 0.26,
          metalness: 0.02,
          clearcoat: 0.36,
          clearcoatRoughness: 0.26,
          envMapIntensity: 0.9,
        });
      } else if (mat.alphaTest > 0) {
        // Bright natural daylight botanical shading with gentle subsurface translucency
        child.material = new THREE.MeshPhysicalMaterial({
          map: mat.map,
          normalMap: mat.normalMap,
          normalScale: new THREE.Vector2(0.85, 0.85),
          roughnessMap: mat.roughnessMap,
          roughness: 0.56,
          metalness: 0.0,
          alphaTest: mat.alphaTest,
          side: THREE.DoubleSide,
          emissive: new THREE.Color('#2D691B'),
          emissiveMap: mat.map,
          emissiveIntensity: 0.24,
          sheen: 0.32,
          sheenRoughness: 0.58,
          sheenColor: new THREE.Color('#DBF7C5'),
          envMapIntensity: 0.85,
        });
      }
    });

    return clone;
  }, [scene, gl]);

  const leafNodes = useMemo(() => {
    const nodes: { obj: THREE.Object3D; baseRx: number; baseRz: number; phase: number }[] = [];
    clonedScene.traverse((child) => {
      if (child.name.startsWith('LeafNode_')) {
        nodes.push({
          obj: child,
          baseRx: child.rotation.x,
          baseRz: child.rotation.z,
          phase: nodes.length * 0.37,
        });
      }
    });
    return nodes;
  }, [clonedScene]);

  const morphScaleRef = useRef(reducedMotion ? 1 : 0.86);

  useFrame(({ clock }, delta) => {
    if (plantGroupRef.current && morphScaleRef.current < 0.999) {
      morphScaleRef.current = THREE.MathUtils.lerp(
        morphScaleRef.current,
        1,
        Math.min(1, delta * 5.2)
      );
      plantGroupRef.current.scale.setScalar(morphScaleRef.current);
    }

    if (reducedMotion || isPausedByVisibility || leafNodes.length === 0) return;
    const t = clock.getElapsedTime();
    for (let i = 0; i < leafNodes.length; i++) {
      const item = leafNodes[i];
      item.obj.rotation.x = item.baseRx + Math.sin(t * 1.05 + item.phase) * 0.015;
      item.obj.rotation.z = item.baseRz + Math.cos(t * 0.82 + item.phase) * 0.012;
    }
  });

  return (
    <group ref={plantGroupRef}>
      <primitive object={clonedScene} scale={0.94} position={[0, 0.05, 0]} />
    </group>
  );
};

/**
 * Renders the main 3D scene and, when hovering/inspecting, renders a true
 * real-time optically magnified sub-view of the exact region under the cursor
 * using PerspectiveCamera.setViewOffset into an UnsignedByteType WebGLRenderTarget.
 */
const LiveMagnifierRenderer: React.FC<{
  hoverRef: React.MutableRefObject<HoverState>;
  magnification: number;
}> = ({ hoverRef, magnification }) => {
  const { gl, scene, camera, size } = useThree();

  const lensBundle = useMemo(() => {
    const rt = new THREE.WebGLRenderTarget(512, 512, {
      type: THREE.UnsignedByteType,
      minFilter: THREE.LinearFilter,
      magFilter: THREE.LinearFilter,
      depthBuffer: true,
    });
    rt.texture.colorSpace = THREE.NoColorSpace;
    rt.texture.generateMipmaps = false;

    const lensCam = new THREE.PerspectiveCamera(35, 1, 0.1, 40);

    const hudScene = new THREE.Scene();
    const hudCam = new THREE.OrthographicCamera(-1, 1, 1, -1, 0.1, 10);
    hudCam.position.set(0, 0, 5);

    const hudMat = new THREE.ShaderMaterial({
      uniforms: {
        tLens: { value: rt.texture },
      },
      vertexShader: LENS_VERTEX_SHADER,
      fragmentShader: LENS_FRAGMENT_SHADER,
      transparent: true,
      depthTest: false,
      depthWrite: false,
      toneMapped: true,
      side: THREE.DoubleSide,
    });

    const hudQuad = new THREE.Mesh(new THREE.PlaneGeometry(1, 1), hudMat);
    hudScene.add(hudQuad);

    return { rt, lensCam, hudScene, hudCam, hudQuad };
  }, []);

  useEffect(() => {
    return () => {
      lensBundle.rt.dispose();
      lensBundle.hudQuad.geometry.dispose();
      (lensBundle.hudQuad.material as THREE.Material).dispose();
    };
  }, [lensBundle]);

  useFrame(() => {
    const prevAutoClear = gl.autoClear;

    // 1. Main transparent canvas render
    gl.setRenderTarget(null);
    gl.setClearColor(0x000000, 0);
    gl.autoClear = true;
    gl.clear();
    gl.render(scene, camera);

    // 2. Live optical magnification pass when pointer/touch magnifier is active
    const hover = hoverRef.current;
    if (hover.active && camera instanceof THREE.PerspectiveCamera && size.width > 0 && size.height > 0) {
      const { rt, lensCam, hudScene, hudCam, hudQuad } = lensBundle;

      const sampleSide = LENS_DIAMETER_PX / Math.max(magnification, 1.2);
      const offsetX = hover.x - sampleSide * 0.5;
      const offsetY = hover.y - sampleSide * 0.5;

      lensCam.fov = camera.fov;
      lensCam.near = camera.near;
      lensCam.far = camera.far;
      lensCam.position.copy(camera.position);
      lensCam.quaternion.copy(camera.quaternion);
      lensCam.setViewOffset(size.width, size.height, offsetX, offsetY, sampleSide, sampleSide);
      lensCam.updateProjectionMatrix();

      gl.setRenderTarget(rt);
      gl.setClearColor(CLEAR_MINT_COLOR, 1);
      gl.clear();
      gl.render(scene, lensCam);
      gl.setRenderTarget(null);

      // Restore transparent clear state
      gl.setClearColor(0x000000, 0);

      // 3. Draw circular magnified lens at exact cursor coordinates
      hudCam.left = -size.width * 0.5;
      hudCam.right = size.width * 0.5;
      hudCam.top = size.height * 0.5;
      hudCam.bottom = -size.height * 0.5;
      hudCam.updateProjectionMatrix();

      hudQuad.position.set(hover.x - size.width * 0.5, size.height * 0.5 - hover.y, 0);
      hudQuad.scale.set(LENS_DIAMETER_PX, LENS_DIAMETER_PX, 1);

      gl.autoClear = false;
      gl.clearDepth();
      gl.render(hudScene, hudCam);
    }

    gl.autoClear = prevAutoClear;
  }, 1);

  return null;
};

const TulsiScene: React.FC<TulsiSceneProps> = ({
  autoRotate,
  reducedMotion,
  isPausedByVisibility,
  controlsRef,
  hoverRef,
  magnification,
}) => {
  const plantGroupRef = useRef<THREE.Group | null>(null);

  return (
    <>
      {/* Bright, soft daylight-balanced botanical studio lighting */}
      <ambientLight intensity={0.82} color="#f8fcf9" />
      <hemisphereLight args={['#ffffff', '#d9f1e5', 0.95]} />
      <directionalLight
        position={[-2.8, 5.2, 4.0]}
        intensity={1.55}
        color="#fffef9"
        castShadow
        shadow-mapSize-width={1024}
        shadow-mapSize-height={1024}
        shadow-bias={-0.0005}
        shadow-camera-near={0.5}
        shadow-camera-far={15}
        shadow-camera-left={-2.6}
        shadow-camera-right={2.6}
        shadow-camera-top={2.6}
        shadow-camera-bottom={-2.6}
      />
      {/* Front fill light to illuminate front-facing leaves & inner foliage cleanly */}
      <directionalLight position={[2.4, 2.1, 4.4]} intensity={0.95} color="#f7fff6" />
      {/* Soft back-rim separation light */}
      <directionalLight position={[0.4, 3.2, -3.8]} intensity={0.85} color="#e2faef" />

      <Environment resolution={256}>
        <group rotation={[-Math.PI / 3, 0, 1]}>
          <Lightformer
            form="circle"
            intensity={2.4}
            color="#ffffff"
            position={[0, 5, -3]}
            scale={6}
          />
          <Lightformer
            form="rect"
            intensity={1.3}
            color="#ebfae3"
            position={[-4, 2, 2]}
            scale={[6, 4, 1]}
          />
          <Lightformer
            form="rect"
            intensity={1.1}
            color="#d8f6ec"
            position={[4, 1, -2]}
            scale={[5, 4, 1]}
          />
        </group>
      </Environment>

      <TulsiPlantModel
        reducedMotion={reducedMotion}
        isPausedByVisibility={isPausedByVisibility}
        plantGroupRef={plantGroupRef}
      />

      <ContactShadows
        position={[0, -0.92, 0]}
        opacity={0.30}
        scale={3.8}
        blur={2.4}
        far={2.6}
        color="#164B38"
      />

      <OrbitControls
        ref={controlsRef}
        target={DEFAULT_TARGET}
        enableZoom={false}
        enablePan={false}
        enableDamping
        dampingFactor={0.07}
        autoRotate={autoRotate && !reducedMotion && !isPausedByVisibility}
        autoRotateSpeed={0.75}
        minPolarAngle={Math.PI / 5}
        maxPolarAngle={Math.PI / 2.04}
      />

      <LiveMagnifierRenderer hoverRef={hoverRef} magnification={magnification} />
    </>
  );
};

interface ErrorBoundaryState {
  hasError: boolean;
  message: string;
}

class CanvasErrorBoundary extends Component<
  { children: React.ReactNode },
  ErrorBoundaryState
> {
  state: ErrorBoundaryState = { hasError: false, message: '' };

  static getDerivedStateFromError(error: Error): ErrorBoundaryState {
    return { hasError: true, message: error.message };
  }

  render() {
    if (this.state.hasError) {
      return (
        <div className="flex h-full w-full flex-col items-center justify-center rounded-[28px] bg-white/80 p-6 text-center border border-[#164B38]/10">
          <AlertCircle className="h-8 w-8 text-[#164B38]" />
          <h3 className="mt-3 font-heading text-sm font-semibold text-[#17251F]">
            3D Botanical Model Unavailable
          </h3>
          <p className="mt-1 max-w-xs text-xs text-[#84918A]">
            Could not initialize WebGL or load <code>{MODEL_PATH}</code> ({this.state.message}).
          </p>
        </div>
      );
    }
    return this.props.children;
  }
}

export const Tulsi3DViewer: React.FC<Tulsi3DViewerProps> = ({
  defaultMagnification = 3,
}) => {
  const containerRef = useRef<HTMLDivElement>(null);
  const controlsRef = useRef<OrbitControlsImpl | null>(null);
  const lensRingRef = useRef<HTMLDivElement>(null);

  const hoverRef = useRef<HoverState>({
    active: false,
    x: 0,
    y: 0,
    ndcX: 0,
    ndcY: 0,
  });

  const [isLensVisible, setIsLensVisible] = useState(false);
  const [touchInspectActive, setTouchInspectActive] = useState(false);
  const magnification = defaultMagnification;
  const [isDragging, setIsDragging] = useState(false);
  const [autoRotate, setAutoRotate] = useState(true);
  const [reducedMotion, setReducedMotion] = useState(false);
  const [isVisible, setIsVisible] = useState(true);
  const [isTabActive, setIsTabActive] = useState(
    typeof document !== 'undefined' ? !document.hidden : true
  );
  const [isLoaded, setIsLoaded] = useState(false);

  useEffect(() => {
    const mq = window.matchMedia('(prefers-reduced-motion: reduce)');
    setReducedMotion(mq.matches);
    const onChange = (e: MediaQueryListEvent) => setReducedMotion(e.matches);
    mq.addEventListener('change', onChange);
    return () => mq.removeEventListener('change', onChange);
  }, []);

  useEffect(() => {
    const onVisChange = () => setIsTabActive(!document.hidden);
    document.addEventListener('visibilitychange', onVisChange);
    return () => document.removeEventListener('visibilitychange', onVisChange);
  }, []);

  useEffect(() => {
    const el = containerRef.current;
    if (!el || typeof IntersectionObserver === 'undefined') return;
    const observer = new IntersectionObserver(
      (entries) => {
        setIsVisible(entries[0]?.isIntersecting ?? true);
      },
      { threshold: 0.05 }
    );
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  const isPausedByVisibility = !isVisible || !isTabActive;

  const updateCursorLens = useCallback((clientX: number, clientY: number) => {
    const el = containerRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    const x = clientX - rect.left;
    const y = clientY - rect.top;

    // Hide lens near bottom controls or outside bounds
    if (x < 0 || x > rect.width || y < 0 || y > rect.height - 48) {
      hoverRef.current.active = false;
      setIsLensVisible(false);
      return;
    }

    hoverRef.current = {
      active: true,
      x,
      y,
      ndcX: (x / Math.max(rect.width, 1)) * 2 - 1,
      ndcY: -(y / Math.max(rect.height, 1)) * 2 + 1,
    };

    if (lensRingRef.current) {
      lensRingRef.current.style.transform = `translate3d(${x - LENS_DIAMETER_PX / 2}px, ${
        y - LENS_DIAMETER_PX / 2
      }px, 0)`;
    }
    setIsLensVisible(true);
  }, []);

  const hideCursorLens = useCallback(() => {
    hoverRef.current.active = false;
    setIsLensVisible(false);
    setTouchInspectActive(false);
  }, []);

  const resetView = useCallback(() => {
    const controls = controlsRef.current;
    if (!controls) return;
    controls.object.position.set(...DEFAULT_CAMERA_POS);
    controls.target.set(...DEFAULT_TARGET);
    controls.update();
  }, []);

  return (
    <div
      ref={containerRef}
      onPointerMove={(e) => {
        if (e.pointerType === 'touch') {
          if (touchInspectActive) {
            updateCursorLens(e.clientX, e.clientY);
          }
          return;
        }
        if (!isDragging) {
          updateCursorLens(e.clientX, e.clientY);
        }
      }}
      onPointerDown={(e) => {
        if (e.pointerType === 'touch') {
          if (!touchInspectActive) {
            setTouchInspectActive(true);
          }
          updateCursorLens(e.clientX, e.clientY);
          return;
        }
        setIsDragging(true);
        hoverRef.current.active = false;
        setIsLensVisible(false);
      }}
      onPointerUp={(e) => {
        if (e.pointerType === 'touch') return;
        setIsDragging(false);
        updateCursorLens(e.clientX, e.clientY);
      }}
      onPointerLeave={(e) => {
        if (e.pointerType === 'touch') return;
        setIsDragging(false);
        hideCursorLens();
      }}
      className="relative h-[340px] sm:h-full min-h-[280px] w-full select-none overflow-visible"
      aria-label="Interactive 3D Krishna Tulsi medicinal plant in white ceramic pot"
    >
      {!isLoaded && (
        <div className="pointer-events-none absolute inset-0 z-10 flex flex-col items-center justify-center gap-2 text-xs text-[#38865C]">
          <Loader2 className="h-7 w-7 animate-spin" />
          <span className="font-medium">Loading Photorealistic 3D Tulsi Model...</span>
        </div>
      )}

      <CanvasErrorBoundary>
        <Canvas
          shadows
          dpr={[1, 2]}
          frameloop={isPausedByVisibility ? 'demand' : 'always'}
          camera={{ position: DEFAULT_CAMERA_POS, fov: 36, near: 0.1, far: 40 }}
          gl={{
            antialias: true,
            alpha: true,
            powerPreference: 'high-performance',
            toneMapping: THREE.ACESFilmicToneMapping,
            toneMappingExposure: 1.12,
          }}
          onCreated={() => setIsLoaded(true)}
          className="cursor-crosshair active:cursor-grabbing"
        >
          <Suspense fallback={null}>
            <TulsiScene
              autoRotate={autoRotate && !touchInspectActive}
              reducedMotion={reducedMotion}
              isPausedByVisibility={isPausedByVisibility}
              controlsRef={controlsRef}
              hoverRef={hoverRef}
              magnification={magnification}
            />
          </Suspense>
        </Canvas>
      </CanvasErrorBoundary>

      {/* Dynamic Circular Magnifying Lens Ring (hidden initially; follows cursor/touch) */}
      <div
        ref={lensRingRef}
        aria-hidden="true"
        className={`pointer-events-none absolute left-0 top-0 z-20 rounded-full transition-[opacity] duration-200 ease-[cubic-bezier(0.22,1,0.36,1)] ${
          isLensVisible ? 'opacity-100' : 'opacity-0'
        }`}
        style={{
          width: LENS_DIAMETER_PX,
          height: LENS_DIAMETER_PX,
          border: '4px solid rgba(255, 255, 255, 0.95)',
          boxShadow:
            '0 22px 46px rgba(22, 75, 56, 0.20), inset 0 0 18px rgba(255, 255, 255, 0.45)',
        }}
      >
        <span className="absolute left-1/2 top-1/2 h-1.5 w-1.5 -translate-x-1/2 -translate-y-1/2 rounded-full bg-white/90 ring-2 ring-[#38865C]/65" />
        <span className="absolute -bottom-6 left-1/2 -translate-x-1/2 whitespace-nowrap rounded-full bg-white/92 px-2.5 py-0.5 text-[10px] font-semibold text-[#164B38] shadow-xs">
          {magnification}x Botanical Zoom
        </span>
      </div>

      {/* Mobile Touch Magnifier Close Pill (only shown when touch-inspecting) */}
      {touchInspectActive && (
        <div className="sm:hidden absolute top-2 left-1/2 -translate-x-1/2 z-30 flex items-center gap-2 rounded-full bg-white/95 px-3.5 py-1.5 shadow-md border border-[#164B38]/12">
          <span className="text-[11px] font-medium text-[#164B38]">
            {magnification}x Inspect · Drag to move
          </span>
          <button
            type="button"
            onClick={hideCursorLens}
            aria-label="Close magnifier"
            className="flex h-5 w-5 items-center justify-center rounded-full bg-[#DDF8D2] text-[#164B38]"
          >
            <X className="h-3 w-3" />
          </button>
        </div>
      )}

      {/* Minimal Floating 3D Controls (Rotation & Reset View; zoom disabled) */}
      <div
        onPointerEnter={() => {
          hoverRef.current.active = false;
          setIsLensVisible(false);
        }}
        className="absolute bottom-2 left-1/2 -translate-x-1/2 z-30 flex items-center gap-1 rounded-full bg-white/90 backdrop-blur-md px-2 py-1.5 shadow-[0_8px_24px_rgba(22,75,56,0.10)] border border-[#164B38]/10"
      >
        <button
          type="button"
          onClick={() => setAutoRotate((prev) => !prev)}
          title={autoRotate ? 'Pause 360° rotation' : 'Resume 360° rotation'}
          aria-label={autoRotate ? 'Pause rotation' : 'Resume rotation'}
          className={`flex h-7 w-7 items-center justify-center rounded-full transition ${
            autoRotate && !reducedMotion
              ? 'bg-[#DDF8D2] text-[#164B38]'
              : 'text-[#84918A] hover:bg-[#F0F9F7] hover:text-[#164B38]'
          }`}
        >
          {autoRotate && !reducedMotion ? (
            <Pause className="h-3.5 w-3.5" />
          ) : (
            <Play className="h-3.5 w-3.5" />
          )}
        </button>
        <button
          type="button"
          onClick={resetView}
          title="Reset camera view"
          aria-label="Reset 3D plant view"
          className="flex h-7 w-7 items-center justify-center rounded-full text-[#164B38] transition hover:bg-[#DDF8D2]"
        >
          <RotateCcw className="h-3.5 w-3.5" />
        </button>
      </div>
    </div>
  );
};

useGLTF.preload(MODEL_PATH);
