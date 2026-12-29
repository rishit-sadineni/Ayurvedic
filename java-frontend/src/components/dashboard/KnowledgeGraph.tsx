import React, { useMemo, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import {
  Background,
  Controls,
  Handle,
  MiniMap,
  Position,
  ReactFlow,
  type Edge,
  type Node,
  type NodeProps,
} from '@xyflow/react';
import '@xyflow/react/dist/style.css';
import {
  ArrowUpRight,
  BookOpen,
  FlaskConical,
  HeartPulse,
  Layers,
  Leaf,
} from 'lucide-react';
import { useApp } from '../../context/AppContext';
import { AYURVEDIC_PLANTS } from '../../data/knowledgeBase';
import type { AyurvedicPlant } from '../../types/ayurveda';
import { getLocalizedStrings, localizeKbFilter, localizePlantTitle } from '../../utils/i18n';

export type RelationLayer =
  | 'family'
  | 'parts'
  | 'symptoms'
  | 'uses'
  | 'preparations'
  | 'references';

interface GraphNodeData extends Record<string, unknown> {
  label: string;
  sublabel: string;
  category: 'plant' | RelationLayer;
  plantId?: string;
  imageUrl?: string;
  relatedPlants?: AyurvedicPlant[];
}

type BotanicalFlowNode = Node<GraphNodeData, 'botanical'>;

const LAYER_STYLES: Record<
  GraphNodeData['category'],
  { bg: string; border: string; text: string; badge: string; tag: string }
> = {
  plant: {
    bg: '#183D32',
    border: '#C2A36C',
    text: '#FFFFFF',
    badge: '#C2A36C',
    tag: 'Focal Plant',
  },
  family: {
    bg: '#245640',
    border: '#A8BBA3',
    text: '#FFFFFF',
    badge: '#E8EFE5',
    tag: 'Botanical Family',
  },
  symptoms: {
    bg: '#F7F5ED',
    border: '#C2A36C',
    text: '#183D32',
    badge: '#183D32',
    tag: 'Associated Symptom',
  },
  parts: {
    bg: '#E8EFE5',
    border: '#397A5B',
    text: '#183D32',
    badge: '#245640',
    tag: 'Plant Part',
  },
  uses: {
    bg: '#FFFFFF',
    border: '#397A5B',
    text: '#26332D',
    badge: '#E8EFE5',
    tag: 'Traditional Use',
  },
  preparations: {
    bg: '#F7F5ED',
    border: '#397A5B',
    text: '#26332D',
    badge: '#C2A36C',
    tag: 'Preparation',
  },
  references: {
    bg: '#FFFFFF',
    border: '#C2A36C',
    text: '#183D32',
    badge: '#F7F5ED',
    tag: 'Reference',
  },
};

const BotanicalNode: React.FC<NodeProps<BotanicalFlowNode>> = ({ data, selected }) => {
  const palette = LAYER_STYLES[data.category];
  return (
    <div
      style={{
        backgroundColor: palette.bg,
        borderColor: selected ? '#C2A36C' : palette.border,
        color: palette.text,
      }}
      className={`min-w-[180px] max-w-[235px] rounded-2xl border-2 px-3.5 py-2.5 shadow-[0_10px_28px_-10px_rgba(24,61,50,0.22)] transition-transform ${
        selected ? 'scale-105 ring-2 ring-[#C2A36C]/40' : ''
      }`}
    >
      <Handle
        type="target"
        position={Position.Left}
        className="!h-2.5 !w-2.5 !border-white !bg-[#C2A36C]"
      />
      <div className="flex items-center gap-2.5">
        {data.imageUrl && (
          <img
            src={data.imageUrl}
            alt=""
            className="h-9 w-9 rounded-xl object-cover border border-[#C2A36C]/50 shrink-0"
          />
        )}
        <div className="min-w-0">
          <div
            style={{ opacity: data.category === 'plant' || data.category === 'family' ? 0.85 : 0.7 }}
            className="text-[10px] font-semibold uppercase tracking-wider"
          >
            {palette.tag}
          </div>
          <div className="truncate text-xs font-semibold">{data.label}</div>
          <div className="truncate text-[11px] opacity-80">{data.sublabel}</div>
        </div>
      </div>
      <Handle
        type="source"
        position={Position.Right}
        className="!h-2.5 !w-2.5 !border-white !bg-[#397A5B]"
      />
    </div>
  );
};

const NODE_TYPES = { botanical: BotanicalNode };

const LAYER_OPTIONS: {
  key: RelationLayer;
  label: string;
  filterKey: string;
  icon: React.ComponentType<{ className?: string }>;
}[] = [
  { key: 'family', label: 'Family', filterKey: 'Medicinal Plants', icon: Layers },
  { key: 'parts', label: 'Plant Parts', filterKey: 'Medicinal Properties', icon: Leaf },
  { key: 'symptoms', label: 'Symptoms', filterKey: 'Symptoms', icon: HeartPulse },
  { key: 'uses', label: 'Traditional Uses', filterKey: 'Traditional Uses', icon: BookOpen },
  { key: 'preparations', label: 'Preparations', filterKey: 'Preparation Methods', icon: FlaskConical },
  { key: 'references', label: 'References', filterKey: 'References', icon: BookOpen },
];

interface KnowledgeGraphProps {
  initialPlantId?: string;
}

export const KnowledgeGraph: React.FC<KnowledgeGraphProps> = ({
  initialPlantId = 'tulsi',
}) => {
  const navigate = useNavigate();
  const { userProfile } = useApp();
  const lang = userProfile.preferences.language;
  const strings = getLocalizedStrings(lang);
  const [selectedPlantId, setSelectedPlantId] = useState(initialPlantId);
  const [activeLayers, setActiveLayers] = useState<RelationLayer[]>([
    'family',
    'parts',
    'symptoms',
    'uses',
    'preparations',
    'references',
  ]);
  const [selectedNodeId, setSelectedNodeId] = useState<string | null>(null);

  const focalPlant = useMemo(
    () => AYURVEDIC_PLANTS.find((p) => p.id === selectedPlantId) || AYURVEDIC_PLANTS[0],
    [selectedPlantId]
  );

  const toggleLayer = (layer: RelationLayer) => {
    setActiveLayers((prev) =>
      prev.includes(layer)
        ? prev.length > 1
          ? prev.filter((l) => l !== layer)
          : prev
        : [...prev, layer]
    );
  };

  const { nodes, edges } = useMemo(() => {
    const flowNodes: BotanicalFlowNode[] = [];
    const flowEdges: Edge[] = [];

    const rootId = `plant-${focalPlant.id}`;
    flowNodes.push({
      id: rootId,
      type: 'botanical',
      position: { x: 40, y: 270 },
      data: {
        label: focalPlant.commonName,
        sublabel: focalPlant.scientificName,
        category: 'plant',
        plantId: focalPlant.id,
        imageUrl: focalPlant.imageUrl,
        relatedPlants: [focalPlant],
      },
    });

    const addCluster = (
      items: string[],
      category: RelationLayer,
      xCol: number,
      yStart: number,
      yStep: number,
      findRelated: (val: string) => AyurvedicPlant[]
    ) => {
      if (!activeLayers.includes(category)) return;
      items.forEach((val, i) => {
        const nodeId = `${category}-${i}`;
        const related = findRelated(val);
        flowNodes.push({
          id: nodeId,
          type: 'botanical',
          position: { x: xCol, y: yStart + i * yStep },
          data: {
            label: val,
            sublabel: `${related.length} plant${related.length === 1 ? '' : 's'} linked`,
            category,
            relatedPlants: related,
          },
        });
        flowEdges.push({
          id: `edge-${rootId}-${nodeId}`,
          source: rootId,
          target: nodeId,
          animated: category === 'symptoms',
          style: {
            stroke: category === 'family' ? '#C2A36C' : '#397A5B',
            strokeWidth: 1.75,
          },
        });
      });
    };

    // Column 1: Family & Parts Used
    addCluster(
      [focalPlant.family],
      'family',
      330,
      30,
      90,
      (fam) => AYURVEDIC_PLANTS.filter((p) => p.family === fam)
    );

    addCluster(
      focalPlant.partsUsed.slice(0, 3),
      'parts',
      330,
      145,
      92,
      (part) =>
        AYURVEDIC_PLANTS.filter((p) =>
          p.partsUsed.some((pp) => pp.toLowerCase().includes(part.split(' ')[0].toLowerCase()))
        )
    );

    // Column 1 bottom: Associated Symptoms
    addCluster(
      focalPlant.associatedSymptoms.slice(0, 3),
      'symptoms',
      330,
      440,
      92,
      (sym) =>
        AYURVEDIC_PLANTS.filter((p) =>
          p.associatedSymptoms.some((s) => s.toLowerCase().includes(sym.split(' ')[0].toLowerCase()))
        )
    );

    // Column 2: Traditional Uses, Preparations, References
    addCluster(
      focalPlant.traditionalUses.slice(0, 2),
      'uses',
      640,
      40,
      98,
      () => [focalPlant]
    );

    addCluster(
      focalPlant.preparationMethods.slice(0, 2),
      'preparations',
      640,
      255,
      98,
      () => [focalPlant]
    );

    addCluster(
      focalPlant.references.slice(0, 2),
      'references',
      640,
      470,
      98,
      (ref) =>
        AYURVEDIC_PLANTS.filter((p) =>
          p.references.some((r) => r.split('—')[0].trim() === ref.split('—')[0].trim())
        )
    );

    return { nodes: flowNodes, edges: flowEdges };
  }, [focalPlant, activeLayers]);

  const inspectedNode = useMemo(() => {
    return nodes.find((n) => n.id === selectedNodeId) || nodes[0];
  }, [nodes, selectedNodeId]);

  return (
    <div className="space-y-5">
      {/* Control Strip */}
      <section className="ayur-card relative z-20 bg-white dark:bg-[#103828] p-4 sm:p-5 space-y-4">
        <div className="flex flex-col lg:flex-row lg:items-center justify-between gap-3">
          <div className="flex items-center gap-3">
            <label
              htmlFor="graph-plant-select"
              className="text-xs font-semibold uppercase tracking-wider text-[#77877C] shrink-0"
            >
              {strings.focalPlantLabel}
            </label>
            <select
              id="graph-plant-select"
              value={selectedPlantId}
              onChange={(e) => {
                setSelectedPlantId(e.target.value);
                setSelectedNodeId(null);
              }}
              className="rounded-full border border-[#183D32]/15 bg-[#F7F5ED] px-4 py-2 text-xs font-semibold text-[#183D32] focus:outline-none"
            >
              {AYURVEDIC_PLANTS.map((p) => (
                <option key={p.id} value={p.id}>
                  {localizePlantTitle(p.id, p.commonName, lang)} ({p.family})
                </option>
              ))}
            </select>
          </div>

          {/* Toggle Relationship Layers */}
          <div className="flex flex-wrap items-center gap-1.5">
            {LAYER_OPTIONS.map((opt) => {
              const Icon = opt.icon;
              const active = activeLayers.includes(opt.key);
              const localizedLabel =
                opt.key === 'family'
                  ? strings.familyLabel
                  : opt.key === 'parts'
                    ? strings.plantPartsUsed
                    : localizeKbFilter(opt.filterKey, lang);
              return (
                <button
                  key={opt.key}
                  type="button"
                  onClick={() => toggleLayer(opt.key)}
                  className={`inline-flex items-center gap-1.5 rounded-full border px-3 py-1.5 text-xs font-medium transition ${
                    active
                      ? 'bg-[#183D32] text-white border-[#183D32]'
                      : 'bg-white text-[#77877C] border-[#183D32]/12 hover:text-[#183D32]'
                  }`}
                >
                  <Icon className={`h-3.5 w-3.5 ${active ? 'text-[#C2A36C]' : ''}`} />
                  {localizedLabel}
                </button>
              );
            })}
          </div>
        </div>
      </section>

      {/* Interactive React Flow Canvas + Node Inspector */}
      <div className="grid grid-cols-1 xl:grid-cols-[1fr_320px] gap-5 items-stretch">
        <section className="ayur-card overflow-hidden h-[560px]">
          <ReactFlow
            nodes={nodes}
            edges={edges}
            nodeTypes={NODE_TYPES}
            onNodeClick={(_, node) => setSelectedNodeId(node.id)}
            fitView
            fitViewOptions={{ padding: 0.16 }}
            minZoom={0.45}
            maxZoom={1.5}
          >
            <Background color="#A8BBA3" gap={22} size={1.2} />
            <Controls className="!rounded-xl !border-[#183D32]/12 !shadow-sm" />
            <MiniMap
              nodeColor={(n) =>
                (n.data as GraphNodeData | undefined)?.category === 'plant'
                  ? '#183D32'
                  : '#397A5B'
              }
              maskColor="rgba(232, 239, 229, 0.55)"
              className="!rounded-xl !border !border-[#183D32]/12"
            />
          </ReactFlow>
        </section>

        {/* Selected Node Inspector */}
        <aside className="ayur-card bg-white p-5 flex flex-col justify-between space-y-4">
          <div className="space-y-4">
            <div className="rounded-2xl bg-[#183D32] p-4 text-white">
              <span className="text-[10px] font-semibold uppercase tracking-[0.14em] text-[#C2A36C]">
                {LAYER_STYLES[inspectedNode.data.category].tag}
              </span>
              <h3 className="mt-1 font-heading text-lg font-semibold leading-snug">
                {inspectedNode.data.label}
              </h3>
              <p className="mt-0.5 text-xs text-[#E8EFE5]/85">
                {inspectedNode.data.sublabel}
              </p>
            </div>

            <div>
              <h4 className="text-[11px] font-semibold uppercase tracking-wider text-[#77877C]">
                {strings.verifiedConnections}
              </h4>
              <div className="mt-2.5 space-y-2 max-h-[300px] overflow-y-auto pr-1">
                {(inspectedNode.data.relatedPlants || []).map((rp) => (
                  <div
                    key={rp.id}
                    className="flex items-center justify-between gap-2.5 rounded-2xl border border-[#183D32]/10 bg-[#F7F5ED]/60 p-2.5"
                  >
                    <div className="flex items-center gap-2.5 min-w-0">
                      <img
                        src={rp.imageUrl}
                        alt={rp.commonName}
                        className="h-9 w-9 rounded-xl object-cover shrink-0"
                      />
                      <div className="min-w-0">
                        <div className="truncate text-xs font-semibold text-[#183D32]">
                          {localizePlantTitle(rp.id, rp.commonName, lang)}
                        </div>
                        <div className="truncate text-[11px] italic text-[#77877C]">
                          {rp.scientificName}
                        </div>
                      </div>
                    </div>
                    <button
                      type="button"
                      onClick={() => setSelectedPlantId(rp.id)}
                      className="rounded-full bg-white border border-[#183D32]/12 px-2.5 py-1 text-[11px] font-medium text-[#183D32] hover:bg-[#183D32] hover:text-white shrink-0"
                    >
                      {strings.focusBtn}
                    </button>
                  </div>
                ))}
              </div>
            </div>
          </div>

          <div className="space-y-2 border-t border-[#183D32]/10 pt-4">
            <button
              type="button"
              onClick={() => navigate(`/knowledge-base?plant=${focalPlant.id}`)}
              className="flex w-full items-center justify-center gap-1.5 rounded-full bg-[#183D32] px-4 py-2.5 text-xs font-medium text-white hover:bg-[#245640]"
            >
              <span>
                {strings.openMonograph}:{' '}
                {localizePlantTitle(focalPlant.id, focalPlant.commonName, lang).split(' (')[0]}
              </span>
              <ArrowUpRight className="h-3.5 w-3.5 text-[#C2A36C]" />
            </button>
            {inspectedNode.data.category === 'symptoms' && (
              <button
                type="button"
                onClick={() =>
                  navigate(`/symptoms?select=${encodeURIComponent(inspectedNode.data.label)}`)
                }
                className="flex w-full items-center justify-center gap-1.5 rounded-full border border-[#183D32]/15 bg-[#F7F5ED] px-4 py-2 text-xs font-medium text-[#183D32] hover:bg-[#E8EFE5]"
              >
                {strings.exploreSymptomAnalyzer}
              </button>
            )}
          </div>
        </aside>
      </div>
    </div>
  );
};
