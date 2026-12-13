import { useState } from 'react';
import { Sparkles, X } from 'lucide-react';

export const MacroPlayground = () => {
  const [testInput, setTestInput] = useState('');

  return (
    <div className="relative w-full">
      <div className="absolute left-4 top-1/2 -translate-y-1/2 text-[#6366F1] pointer-events-none flex items-center">
        <Sparkles className="w-5 h-5" />
      </div>
      <input
        id="macro-test-input"
        aria-label="Test Input:"
        type="text"
        value={testInput}
        onChange={(e) => setTestInput(e.target.value)}
        placeholder="Test your macros here..."
        className="w-full pl-12 pr-12 py-3.5 bg-[#121214] border border-[#27272A] rounded-xl text-white placeholder-[#71717A] focus:outline-none focus:border-[#6366F1] focus:ring-4 focus:ring-[#6366F1]/20 transition-all shadow-sm text-[15px] font-mono"
      />
      {testInput && (
        <button
          onClick={() => setTestInput('')}
          className="absolute right-3 top-1/2 -translate-y-1/2 text-[#A1A1AA] hover:text-white hover:bg-[#27272A] p-2 rounded-xl transition-all"
          title="Clear test input"
        >
          <X className="w-5 h-5" />
        </button>
      )}
    </div>
  );
};
