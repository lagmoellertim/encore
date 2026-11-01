import React from 'react';

export type MainNavTab = 'library' | 'downloader' | 'settings';

interface NavbarProps {
  activeTab: MainNavTab;
  onSelectTab: (tab: MainNavTab) => void;
}

export const Navbar: React.FC<NavbarProps> = ({
  activeTab,
  onSelectTab,
}) => {
  const tabs: { id: MainNavTab; label: string }[] = [
    { id: 'library', label: 'Tracks' },
    { id: 'downloader', label: 'Store' },
    { id: 'settings', label: 'Settings' },
  ];

  return (
    <header className="relative z-30 h-16 px-8 flex items-center justify-between border-b border-white/5 bg-[#0C0E17] flex-shrink-0 select-none">
      {/* 1. Left: Brand Crest & Console Tabs */}
      <div className="flex items-center space-x-6">
        <div
          className="flex items-center space-x-3 cursor-pointer group"
          onClick={() => onSelectTab('library')}
        >
          <div className="w-8 h-8 rounded-lg bg-gradient-to-br from-violet-600 to-indigo-600 flex items-center justify-center shadow-md font-black text-xs text-white tracking-tighter">
            AK
          </div>
          <div className="flex items-center space-x-2">
            <span className="text-sm font-black tracking-widest uppercase text-white">
              AURAKARAOKE
            </span>
            <span className="text-[10px] px-1.5 py-0.5 rounded bg-white/10 text-slate-400 font-bold uppercase tracking-wider">
              PRO
            </span>
          </div>
        </div>

        {/* 2. Console Mode Tabs */}
        <nav className="ml-6 flex items-center space-x-1">
          {tabs.map((tab) => {
            const isActive = activeTab === tab.id;
            return (
              <button
                key={tab.id}
                type="button"
                onClick={() => onSelectTab(tab.id)}
                className={`relative px-5 py-2 text-xs font-extrabold tracking-wider uppercase transition-colors ${
                  isActive ? 'text-white' : 'text-slate-400 hover:text-white'
                }`}
              >
                <span>{tab.label}</span>
                {isActive && (
                  <span className="absolute bottom-0 left-2 right-2 h-0.5 bg-violet-500 shadow-[0_0_8px_#8B5CF6]" />
                )}
              </button>
            );
          })}
        </nav>
      </div>
    </header>
  );
};
