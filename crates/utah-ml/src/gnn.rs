use petgraph::graph::{NodeIndex, UnGraph};
use utah_ir::{Function, ValueId};

/// Graph Neural Network-inspired register allocator.
pub struct GnnRegisterAllocator {
    pub num_registers: usize,
}

#[derive(Debug, Clone)]
pub struct RegAllocResult {
    pub spills: usize,
    pub register_assignments: Vec<(ValueId, usize)>,
    pub interference_edges: usize,
}

impl Default for GnnRegisterAllocator {
    fn default() -> Self {
        Self { num_registers: 16 }
    }
}

impl GnnRegisterAllocator {
    pub fn allocate(&self, func: &Function) -> RegAllocResult {
        let mut graph = UnGraph::<ValueId, ()>::new_undirected();
        let mut node_map = std::collections::HashMap::new();

        for block in &func.region.blocks {
            let live: Vec<ValueId> = block
                .ops
                .iter()
                .flat_map(|op| op.results.iter().map(|r| r.id))
                .collect();

            for &v in &live {
                node_map.entry(v).or_insert_with(|| graph.add_node(v));
            }

            for i in 0..live.len() {
                for j in (i + 1)..live.len() {
                    let a = node_map[&live[i]];
                    let b = node_map[&live[j]];
                    if !graph.contains_edge(a, b) {
                        graph.add_edge(a, b, ());
                    }
                }
            }
        }

        let mut assignments = Vec::new();
        let mut spills = 0usize;
        let mut used_regs = std::collections::HashSet::new();

        for node in graph.node_indices() {
            let value = graph[node];
            let neighbors: Vec<usize> = graph
                .neighbors(node)
                .filter_map(|n| assignments.iter().find(|(v, _)| *v == graph[n]).map(|(_, r)| *r))
                .collect();

            let reg = (0..self.num_registers)
                .find(|r| !neighbors.contains(r))
                .unwrap_or_else(|| {
                    spills += 1;
                    self.num_registers
                });

            if reg < self.num_registers {
                used_regs.insert(reg);
            }
            assignments.push((value, reg));
        }

        RegAllocResult {
            spills,
            register_assignments: assignments,
            interference_edges: graph.edge_count(),
        }
    }
}
