# src2 Architecture Overview

This document provides a comprehensive overview of the application architecture in the `src2` directory, focusing on the key components, their interactions, and how they leverage ratatui v0.30.

## Table of Contents

1. [High-Level Architecture](#high-level-architecture)
2. [App Module](#app-module)
3. [Executor Module](#executor-module)
4. [Highlighting Module](#highlighting-module)
5. [UI Module](#ui-module)
6. [Main Application Flow](#main-application-flow)
7. [ratatui v0.30 Integration](#ratatui-v030-integration)

## High-Level Architecture

The src2 directory implements a modern terminal user interface (TUI) application with a clear separation of concerns:

```
src2/
├── app/           # Application logic and state management
├── executor/      # Command execution and process management
├── highlighting/  # Syntax highlighting services
├── ui/            # User interface components and rendering
└── main.rs        # Application entry point and initialization
```

This architecture follows a clear pattern:
- **Model**: Maintained in the app module
- **View**: Implemented in the ui module
- **Controller**: Split between app event handling and executor module

## App Module

The app module manages application state and business logic:

### Key Components

1. **Commands**: Command parsing, execution, and management
   - Command routing to appropriate handlers
   - Built-in command implementations

2. **Completion**: Tab completion services
   - Path completion
   - Command completion
   - Argument completion

3. **Cursor**: Cursor position management
   - Position tracking
   - Movement logic

4. **History**: Command history management
   - In-memory history storage
   - Persistent history with file I/O
   - Navigation through history

5. **Messages**: Application message types
   - Structured message definitions
   - Priority levels

6. **Types**: Core data types
   - Application-specific type definitions
   - Shared structures

### State Management

The app module maintains the central application state, including:
- Active sessions and processes
- Command history
- UI state (current view, selections)
- Application configuration

## Executor Module

The executor module handles command execution and process management:

### Key Features

1. **Process Execution**:
   - Spawning processes
   - Stream handling (stdin, stdout, stderr)
   - Termination and signal handling

2. **Shell Integration**:
   - Shell command parsing
   - Environment variable handling
   - Working directory management

3. **Asynchronous Execution**:
   - Non-blocking process execution
   - Output streaming to UI
   - Resource cleanup

### Implementation Pattern

The executor follows the "Hidden Box/Pin" pattern for async operations:
- Synchronous interfaces with internal async handling
- Channel-based communication for process output
- Clean resource management with proper termination

## Highlighting Module

The highlighting module provides syntax highlighting services:

### Features

1. **Shell Command Highlighting**:
   - Keyword recognition
   - Command highlighting
   - Syntax-aware styling

2. **Code Highlighting**:
   - Language detection
   - Multiple language support
   - Theme integration

3. **Style Conversion**:
   - Converting between syntect and ratatui styles
   - Color space mapping
   - Style attribute handling

### Integration

The highlighting module uses syntect for robust syntax highlighting while providing a clean interface for TUI integration:
- Lazy-loaded syntax definitions
- Cached highlighting for performance
- Terminal-friendly output

## UI Module

The UI module implements the visual components and rendering:

### Key Components

1. **Command Input**: Command line input handling
   - Input styling
   - Syntax highlighting
   - Completion display

2. **Tab View**: Multi-tab interface
   - Tab management
   - Content switching
   - Tab status indication

3. **Unified View**: Integrated display
   - Combined output and input
   - Streamlined interface

4. **Theme**: Visual styling
   - Color definitions (Dracula theme)
   - Style consistency

5. **Throbber**: Loading indicator
   - Animated progress
   - Activity indication

6. **Utilities**: UI helper functions
   - Border styling
   - Layout calculations
   - Widget enhancements

7. **Widgets**: Custom widget definitions
   - Application-specific widgets
   - Enhanced widget behaviors

### Rendering

The UI module leverages ratatui v0.30's rendering capabilities:
- Frame-based drawing
- Buffer manipulation
- Widget composition

## Main Application Flow

The main.rs file ties everything together:

1. **Initialization**:
   - Terminal setup
   - State initialization
   - Component registration

2. **Event Loop**:
   - Event handling
   - State updates
   - Rendering

3. **Cleanup**:
   - Resource deallocation
   - Terminal restoration
   - Exit handling

### Event Handling

The application implements a robust event handling system:
- Terminal events (keyboard, resize)
- Application events (command completion, process output)
- Timed events (animations, periodic updates)

## ratatui v0.30 Integration

### Core Concepts

1. **Split Crate Architecture**:
   - Using ratatui-core for fundamental types
   - Integration with ratatui-widgets for standard components
   - Backend-specific adapters for terminal handling

2. **Widget Implementation**:
   - Stateful widget pattern
   - Buffer manipulation
   - Layout management

3. **Styling**:
   - Consistent theme application
   - Terminal capability awareness
   - Rich text formatting

### Performance Optimizations

The application leverages ratatui v0.30's performance features:
- Efficient buffer operations
- Smart redrawing
- Layout caching

## Component Interactions

The architecture facilitates clean component interactions:

```
┌─────────────────┐       ┌───────────────────┐
│  User Input     │───────▶  Command Input    │
└─────────────────┘       └───────────┬───────┘
                                     │
┌─────────────────┐       ┌──────────▼────────┐
│  Syntax         │◀──────▶  Command Parsing  │
│  Highlighting   │       └──────────┬────────┘
└─────────────────┘                 │
                                    │
┌─────────────────┐       ┌─────────▼─────────┐
│  History        │◀──────▶  Command Execution │
│  Management     │       └─────────┬─────────┘
└─────────────────┘                │
                                   │
┌─────────────────┐      ┌─────────▼─────────┐
│  UI Rendering   │◀─────┤  Output Processing │
└─────────────────┘      └───────────────────┘
```

This architecture enables a responsive, feature-rich terminal application with clean separation of concerns and robust event handling.
