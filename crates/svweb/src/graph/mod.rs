//! Product-agnostic graph authoring primitives.
//!
//! Geometry, viewport, and interaction state compile natively and can be
//! tested without a browser. Rendering components are available on WASM.
//! This module deliberately knows nothing about voice agents, persistence, or
//! collaborative documents.

pub mod geometry;
pub mod interaction;
pub mod viewport;

#[cfg(target_arch = "wasm32")]
mod canvas;
#[cfg(target_arch = "wasm32")]
mod edge;
#[cfg(target_arch = "wasm32")]
pub mod fixture;
#[cfg(target_arch = "wasm32")]
mod node;
#[cfg(target_arch = "wasm32")]
mod port;

pub use geometry::{Point, Rect, Size, bezier_path, port_anchor};
pub use interaction::{
    EdgeDrag, EdgeEndpoint, GraphInteraction, NodeDrag, PortDirection, PortKeyboardAction,
    Selection, keyboard_nudge, keyboard_port_action,
};
pub use viewport::GraphViewport;

#[cfg(target_arch = "wasm32")]
pub use canvas::GraphCanvas;
#[cfg(target_arch = "wasm32")]
pub use edge::{GraphEdge, GraphEdgePreview};
#[cfg(target_arch = "wasm32")]
pub use node::GraphNode;
#[cfg(target_arch = "wasm32")]
pub use port::{GraphPort, GraphPortState};
