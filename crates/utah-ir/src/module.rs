use crate::{Dialect, Operation, Type, ValueId};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Block {
    pub label: String,
    pub ops: Vec<Operation>,
    pub args: Vec<(String, Type)>,
}

impl Block {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            ops: Vec::new(),
            args: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Region {
    pub blocks: Vec<Block>,
    pub entry: String,
}

impl Region {
    pub fn new(entry: impl Into<String>) -> Self {
        let entry = entry.into();
        Self {
            blocks: vec![Block::new(&entry)],
            entry,
        }
    }

    pub fn entry_block_mut(&mut self) -> &mut Block {
        let entry = self.entry.clone();
        self.blocks
            .iter_mut()
            .find(|b| b.label == entry)
            .expect("entry block missing")
    }

    pub fn block_mut(&mut self, label: &str) -> Option<&mut Block> {
        self.blocks.iter_mut().find(|b| b.label == label)
    }

    pub fn add_block(&mut self, block: Block) {
        self.blocks.push(block);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Function {
    pub name: String,
    pub params: Vec<(String, Type)>,
    pub ret: Type,
    pub region: Region,
    pub dialect: Dialect,
    pub attrs: IndexMap<String, String>,
    pub semantic_hash: Option<String>,
    pub next_value_id: u32,
}

impl Function {
    pub fn new(name: impl Into<String>, dialect: Dialect) -> Self {
        Self {
            name: name.into(),
            params: Vec::new(),
            ret: Type::void(),
            region: Region::new("entry"),
            dialect,
            attrs: IndexMap::new(),
            semantic_hash: None,
            next_value_id: 0,
        }
    }

    pub fn fresh_id(&mut self) -> ValueId {
        let id = ValueId(self.next_value_id);
        self.next_value_id += 1;
        id
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Module {
    pub name: String,
    pub functions: Vec<Function>,
    pub globals: IndexMap<String, Type>,
    pub dialect_stack: Vec<Dialect>,
    pub metadata: IndexMap<String, String>,
}

impl Module {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            functions: Vec::new(),
            globals: IndexMap::new(),
            dialect_stack: vec![
                Dialect::utah_high(),
                Dialect::utah_mid(),
                Dialect::utah_low(),
                Dialect::utah_target(),
                Dialect::utah_uml(),
            ],
            metadata: IndexMap::new(),
        }
    }

    pub fn function(&self, name: &str) -> Option<&Function> {
        self.functions.iter().find(|f| f.name == name)
    }

    pub fn function_mut(&mut self, name: &str) -> Option<&mut Function> {
        self.functions.iter_mut().find(|f| f.name == name)
    }
}
