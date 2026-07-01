use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TypeKind {
    Void,
    Bool,
    I8,
    I16,
    I32,
    I64,
    F32,
    F64,
    Ptr(Box<Type>),
    Array { element: Box<Type>, length: u64 },
    Tensor { element: Box<Type>, shape: Vec<u64> },
    Struct { fields: Vec<(String, Type)> },
    Function { params: Vec<Type>, ret: Box<Type> },
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Type {
    pub kind: TypeKind,
}

impl Type {
    pub fn i64() -> Self {
        Self { kind: TypeKind::I64 }
    }

    pub fn i32() -> Self {
        Self { kind: TypeKind::I32 }
    }

    pub fn bool() -> Self {
        Self { kind: TypeKind::Bool }
    }

    pub fn void() -> Self {
        Self { kind: TypeKind::Void }
    }

    pub fn f64() -> Self {
        Self { kind: TypeKind::F64 }
    }

    pub fn ptr(inner: Type) -> Self {
        Self {
            kind: TypeKind::Ptr(Box::new(inner)),
        }
    }

    pub fn tensor(element: Type, shape: Vec<u64>) -> Self {
        Self {
            kind: TypeKind::Tensor {
                element: Box::new(element),
                shape,
            },
        }
    }

    pub fn is_numeric(&self) -> bool {
        matches!(
            self.kind,
            TypeKind::I8
                | TypeKind::I16
                | TypeKind::I32
                | TypeKind::I64
                | TypeKind::F32
                | TypeKind::F64
        )
    }
}

impl std::fmt::Display for Type {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.kind {
            TypeKind::Void => write!(f, "void"),
            TypeKind::Bool => write!(f, "bool"),
            TypeKind::I8 => write!(f, "i8"),
            TypeKind::I16 => write!(f, "i16"),
            TypeKind::I32 => write!(f, "i32"),
            TypeKind::I64 => write!(f, "i64"),
            TypeKind::F32 => write!(f, "f32"),
            TypeKind::F64 => write!(f, "f64"),
            TypeKind::Ptr(t) => write!(f, "*{t}"),
            TypeKind::Array { element, length } => write!(f, "[{element}; {length}]"),
            TypeKind::Tensor { element, shape } => {
                write!(f, "tensor<{element}>[")?;
                for (i, d) in shape.iter().enumerate() {
                    if i > 0 {
                        write!(f, "x")?;
                    }
                    write!(f, "{d}")?;
                }
                write!(f, "]")
            }
            TypeKind::Struct { fields } => {
                write!(f, "{{")?;
                for (i, (n, t)) in fields.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{n}: {t}")?;
                }
                write!(f, "}}")
            }
            TypeKind::Function { params, ret } => {
                write!(f, "fn(")?;
                for (i, p) in params.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{p}")?;
                }
                write!(f, ") -> {ret}")
            }
        }
    }
}
